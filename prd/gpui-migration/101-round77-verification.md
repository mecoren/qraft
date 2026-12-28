# 第 77 轮验收：desktop-gpui 升级 GPUI Kit 1.2 与功能 / UI / 性能三阶段（2026-12-29）

> 计划：`prd/gpui-migration/100-round77-full-pipeline-plan.md`
> 起始：`main` @ `61137bac`（已 `git fetch`，`main == origin/main`，本地无其他分支可合并，工作区干净）
> 技术栈：crates.io 最新稳定 `gpui-kit 1.2.0`（2026-12-28 发布）/ `gpui-base 1.2.0` / `gpui-component 1.2.0` / `gpui-kit-assets 1.2.0` / GPUI Fast `0.1.25` / 官方 `gpui 0.3.0`；`vendor/ratex-gpui` 改接 `gpui-fast =0.1.25`。
> 边界：仅改 `apps/desktop-gpui`（含 `crates/qraft-editor-gpui`）、`crates/qraft-editor`、`vendor/ratex-gpui`、共享双语源与生成物、`scripts/check-gpui-parity.mjs` 与 `prd/gpui-migration` / `docs` 文档；不改 Tauri / Rune / NSH / mobile-cmp 业务代码，不改 `toolId` / 已发布数据契约 / 版本锁，不新增网络访问。

## 1. 提交与合并

| 阶段 | 提交 | 合并到 `main` |
| --- | --- | --- |
| 计划 | `fd6a9fe7 docs(gpui): 落盘第77轮升级与三阶段全流程计划` | `1ddf7b5d merge(gpui): 合并第77轮计划与GPUI Kit 1.2升级` |
| 阶段零 栈升级 | `74212615 chore(gpui): 升级 gpui-kit 至 1.2.0 与 GPUI Fast 0.1.25` | 同上 |
| 阶段一 功能对齐 | `37d5d9f2 feat(gpui): 补齐编辑器重命名符号与参数提示` | `b81e4a9c merge(gpui): 合并第77轮功能对齐` |
| 阶段二 UI 优化 | `13f89ed7 style(gpui): 打磨编辑器工作区可访问性与重命名浮层` | `615b5953 merge(gpui): 合并第77轮UI优化` |
| 阶段三 性能优化 | `e00bb02b perf(gpui): 缓存文档 LF 文本并优化查找热路径` | `14c4694e merge(gpui): 合并第77轮性能优化` |
| 验收文档 | 本轮收口提交 | 随后合并 `main` 并推送 |

## 2. 阶段零：最新 GPUI Kit 栈升级

- crates.io 最新版本核对：`gpui-kit 1.2.0`（2026-12-28T06:48Z 发布，`max_version = 1.2.0`），配套 `gpui-base 1.2.0`、`gpui-component 1.2.0`、`gpui-kit-assets 1.2.0`、GPUI Fast `0.1.25`；官方 `gpui` 保持 `0.3.0`（gpui-kit 1.2 依赖图）。
- 依赖与锁：`apps/desktop-gpui/Cargo.toml`（依赖 + dev-dependencies）与 `crates/qraft-editor-gpui/Cargo.toml` 钉 `gpui-kit = "=1.2.0"`；`vendor/ratex-gpui/Cargo.toml` 改接 `gpui-fast = "=0.1.25"`；`Cargo.lock` 由 `cargo update -p gpui-kit --precise 1.2.0` 刷新（gpui-base/gpui-component/gpui-component-macros/gpui-fast 全套 0.1.25/gpui-kit/gpui-kit-assets 升级，仍无 `gpui-pre`）。
- 版本口径：About 框架标签改为 `GPUI (gpui-kit 1.2)`；`scripts/check-gpui-parity.mjs` 的锁版契约更新为 `gpui-kit 1.2.0` / `GPUI Fast 0.1.25` / `gpui 0.3.0` / `ratex-gpui =0.1.25`。
- 1.2.0「Upgrading from 1.1」差异核对（本壳结论）：
  - 无公开 API 移除或签名变更，1.1 代码零改动通过编译（`cargo check --all-targets --locked` 通过）。
  - `AlertDialog` OK 主按钮聚焦：本壳未使用 `AlertDialog`（自研 Picker 模态）。
  - `input::Rename` 动作名冲突：本壳 `state/actions.rs` 无名为 `Rename` 的动作，无冲突。
  - `Switch` 随 rem 缩放 / `Input` 省略与键盘可达 / `Tabs` / `Toolbar` 改动：本壳设置页与工具输入框使用 gpui-component 原语，全量测试通过。
  - `EditorState` 括号配对高亮、DataTable 单元格选区、TabBar 拖拽插入线、菜单首项高亮、`Alt/F10` 进 AppMenuBar：作用于 gpui-component 自身组件；本壳主编辑器为自研 `qraft-editor-gpui`，不受影响。
- 验收：`cargo check --all-targets --locked` 通过；`cargo test --locked` **733 passed / 0 failed / 2 ignored**（与升级前一致）；`cargo fmt --all -- --check` 通过；`check-gpui-parity` **20/20**。

## 3. 阶段一：功能对齐（对标 Tauri / Monaco 编辑器能力）

| 项 | 实现 | 验证 |
| --- | --- | --- |
| F1.1 编辑器 F2 重命名符号 | `logic/lang_service.rs` 新增 `rename_plan(text, byte, language)` / `valid_identifier` / `code_mask` / `identifier_occurrences`：取光标处标识符并校验（拒绝关键字、字面量、非法首字符），逐字节分类代码区（跳过 `//`、`/* */`、Python `#`、SQL `--`、单/双/反引号与三引号字符串；Rust 区分生命周期与字符字面量），返回全部同词标识符区间；`text_editor` 新增 `Picker::RenameSymbol { original, occurrences }`：F2 打开预填原名的输入浮层，Enter 校验新名（有效标识符且不同于原名），非法时保留浮层并给出状态提示；`qraft-editor-gpui::CodeEditorState::replace_byte_ranges` 复用 `qraft_editor::Replace` + `TextModel::apply_edits`，一次批量替换进入共享撤销栈（单次 Ctrl+Z 恢复），越界区间不修改文档 | 单测：`rename_plan_collects_code_occurrences_and_skips_strings_comments`（3 处代码区出现、跳过字符串/注释、字符串内与 `let` 关键字返回 `None`、JS 注释跳过）、`valid_identifier_rejects_keywords_and_invalid_shapes`；组件测试 `replace_byte_ranges_applies_rename_as_single_undo_step`（3 处替换 + 单次撤销 + 越界拒绝）；交互测试 `editor_rename_symbol_renames_occurrences_and_single_undo_restores`（模拟 F2 打开浮层 → 非法名 `2bad` 保留浮层 → 改为 `sum` → 仅代码区 3 处替换 → Ctrl+Z 一次恢复） |
| F1.2 编辑器参数提示（Signature Help） | `logic/lang_service.rs` 新增 `signature_help(text, byte, language)` / `SignatureHelp { name, prefix, parameters, active_parameter }`：从光标反向匹配未闭 `(`，解析被调标识符（支持 Rust 宏 `!`、路径/方法尾标识符、拒绝控制关键字），按文档内函数声明解析参数（Rust `fn`、Python `def`、Go `func`、JS `function`/方法、Java/C 返回 `{` 形态；支持泛型与多行声明），未命中时查内建函数签名表（`println!`/`format!`/`assert!`/`parseInt`/`range`/`len`/`append`/`printf` 等 23 项）；顶层逗号计数得到活动参数；`qraft-editor-gpui` 新增 `SignatureHelpPopup` 状态与 `set_signature_help` / `clear_signature_help` / `signature_help_snapshot`，`render_signature_help` 画布浮层沿用 hover 浮层的定位/视口夹取/圆角 8px/1px 描边/阴影/popover 底，签名等宽字体、活动参数主色加粗；`text_editor` 在每次 Change 后刷新（`≤256KB` 文档，超大文档直接关闭以免每键全文扫描），Esc / 方向键 / Home-End-PageUp-Down / Tab / 鼠标点击 / 切换 Tab 清除 | 单测：`signature_help_resolves_declared_functions_and_tracks_active_parameter`（Rust 声明、活动参数 2→0、嵌套 `add(add(1, 2), 3)` 内外层）、`signature_help_handles_builtins_and_other_language_families`（`println!` 宏、Python、Go、C 声明）、`signature_help_returns_none_outside_call_context_or_unknown_callee`；组件测试 `signature_help_popup_renders_clamps_and_clears`（快照、视口内夹取、清除后无节点）；交互测试 `editor_signature_help_tracks_active_parameter_and_dismisses`（输入 `greet(` 显示 `fn greet` 活动参数 0 → 输入 `"a", ` 活动参数 1 → Esc 收起） |
| F1.3 能力台账与文档对齐 | `01-ui-parity-inventory.md` 与 `.parts/01e-tools-3.md`：`TOOL-text_editor-020` Markdown 三视图由「砍掉(CAP-04)」改记已实现（第 76 轮落地，补记 2026-12-29 复核，状态分布更新为 713/399/155）；`71-capability-ledger.md` 新增 `TOOL-text_editor-006`（重命名符号 / 参数提示），更新为 109 行 105 已实现 / 4 降级 / 0 砍掉（3.7%）；`04-capability-decision-table.md`、`42-parity-report.md`、`PORTABLE-README.md`、`docs/three-shell-comparison.md` 框架口径更新为 `gpui-kit 1.2.0` / GPUI Fast `0.1.25` | `check-gpui-parity` 20/20、`check-gpui-tools` 46/46、`check-gpui-capability-ledger` 通过、`check-gpui-ledger --strict` 通过 |
| F1.4 键位与菜单对齐 | `state/actions.rs` 新增 `EditorRenameSymbol`，`f2` 同时绑定 `EDITOR_KEY_CONTEXT` 与 `Input && mode == editor`（F12 转到定义保持不变）；编辑器右键菜单追加「重命名符号」（`editor-menu-rename-symbol`，与命名风格/大小写切换同组）；i18n 新增 7 个 key（zh/en 成对），生成 GPUI 双语表 | `text_editor_context_menu_cycles_naming_and_toggles_case` 扩展断言：右键菜单存在「重命名符号」项、点击后打开预填 `hello_world` 的重命名浮层；i18n 静态扫描 2374 键 0 违规 |

阶段一提交：`feat(gpui): 补齐编辑器重命名符号与参数提示`；合并 `main`（`b81e4a9c`）并推送。

## 4. 阶段二：UI 优化

| 项 | 实现 | 验证 |
| --- | --- | --- |
| U1.1 编辑器工作区 chrome 可访问性与键盘可达（第 76 轮 U1.5 遗留） | `TextEditorView` 新增 `chrome_focus: RefCell<HashMap<String, FocusHandle>>` 与 `chrome_focus_handle`（会话内稳定焦点句柄）。对齐 PDF/Office 标签栏既有模式：Tab 栏容器 `role=TabList` + `aria_label`；每个 Tab 项 `role=Tab`、`aria_selected`、`aria_label`、`track_focus`、Enter/Space 激活、焦点环 `focus_ring_inside(primary 60%, 6px)`、关闭按钮 `close_focus`（Tab 移动 + Enter/Space 关闭）；溢出按钮补 `accessibility_label`；左栏「打开的编辑器」行 `role=Button`、`aria_label`、焦点/Enter/Space 激活/焦点环，关闭按钮 `role=Button` + `aria_label`；左栏头三动作（新建/全部保存/全部关闭）`role=Button`、`aria_label`、焦点/Enter/Space/焦点环；状态栏（行/列、缩进、编码、行尾、语言徽标）全部升级为可聚焦按钮：`role=Button`、`aria_label`（i18n 独立说明 key）、`test_support`、焦点环、Enter/Space 激活（Tab/Shift+Tab 在 chrome 间移动）；新增 6 个 zh/en 成对文案并重新生成 GPUI 双语表 | 新交互测试 `text_editor_chrome_is_keyboard_accessible_and_a11y_unique`：`simulate_accessibility_activation` 后布局无重复 a11y 节点断言；聚焦 `tab-1` + Enter → 激活首个 Tab；聚焦 `side-tab-2` + Space → 切回第二个 Tab；聚焦 `status-pos` 位置项 + Enter → 打开 `editor-goto-picker` 浮层，Esc 收起；`window.try_find` 验证标签/侧栏行节点存在 |
| U1.2 重命名与参数提示浮层视觉 | 重命名浮层（`editor-name-picker`，380px 圆角 12px 弹层）在输入框下方新增 muted 计数提示 `editor-rename-count`（「将替换 N 处同名标识符」，复用 `i18n::t_with`）；参数提示浮层与 hover/completion 浮层共享同一视觉语言（popover 底、1px `theme.border` 90%、0 4px 8px 阴影、8px 圆角、等宽 12px/18px 行高、活动参数主色 + SEMIBOLD），仅静态呈现（无动效，减少动效天然一致） | 重命名交互测试断言 `editor-rename-count` 节点存在；组件与交互测试断言签名浮层渲染/夹取/清除 |
| U1.3 1.2.0 行为差异视觉回归 | 升级后 `Switch` 随 rem 缩放、`Input` 占位省略与禁用整体淡出、滚动条行为等变化由 gpui-component 统一提供；全量 741 个 GPUI 交互/单元测试回归通过，无布局或快照类失败 | `cargo test --locked --workspace` 全绿；`cargo fmt --all -- --check`、clippy `-D warnings` 全绿 |

阶段二提交：`style(gpui): 打磨编辑器工作区可访问性与重命名浮层`；合并 `main`（`615b5953`）并推送。

## 5. 阶段三：性能优化

| 项 | 实现 | 验证 |
| --- | --- | --- |
| P1.1 `TextDocument` LF 文本缓存 | `crates/qraft-editor/src/document.rs` 增加 `lf_cache: RefCell<Option<Rc<str>>>` 与 `text_lf_cached(&self) -> Rc<str>`（首次按行 `join("\n")`，同版本重复读取零拷贝；`text_lf()` 保持 `String` 兼容返回）；`invalidate_line_index()` 同时清空行首索引与 LF 缓存（已审计 `lines` 直接修改仅 `edit.rs:603` 一处且随后必调 `invalidate_line_index`）。热路径切换到缓存：`search.rs` 的 `find_matches_limited_with` / `replace_all_with` / `replace_all_edits_with`，`qraft-editor-gpui` 的 `find.rs`（当前匹配替换、选区内全部替换）、`lib.rs::selection_text`、`command.rs::selections_clipboard_text` | 新单测 `text_lf_cached_matches_join_and_invalidates_after_edit`（CRLF 归一化、`Rc::ptr_eq` 零拷贝、直接改行并失效后重建）；`crates/qraft-editor` 264 passed / 0 failed |
| P1.2 查找热路径 | `find.rs::extend_literal_matches`（增量输入查询字符时的快速路径）由「每个旧匹配 `chars().skip().take().collect::<String>()` 分配」改为「`char_indices().nth()` 切片比较 `&str` 零分配」；`refresh_signature_help` 增加 `SIGNATURE_HELP_MAX_BYTES = 256KB` 门槛，超大文档每键不再做全文代码区扫描（直接清除参数提示） | 既有查找/替换测试全绿；帧探针查找场景 median 6.049→**4.044ms**、p95 12.743→**8.068ms**（第 76 轮同机基线） |
| P1.3 实测前后 | `text_lf_cache_probe`（`crates/qraft-editor`，100k 行文档、100 次调用）：`join_each=1.9632154s` vs `cached=17.3596ms`（含首次重建）→ 约 **113×**；编辑器帧探针 7 场景复跑见 §5.1 | 探针输出见下；7/7 通过预算（滚动 ≤8ms、键入/查找/minimap ≤16ms） |

### 5.1 帧探针最终读数（`--profile probe`，`--ignored --nocapture --test-threads=1`）

```text
decorated_editor_scroll_frame_time[100000 lines, minimap + sticky] (n=8): median 4.552 / p95 6.246 ms
editor_find_keystroke_frame_time[100000 lines, 96 keystrokes] (n=96): median 4.044 / p95 8.068 ms
editor_scroll_frame_time[10000 lines] (n=300): median 2.611 / p95 4.194 ms
editor_scroll_frame_time[100000 lines] (n=600): median 2.061 / p95 3.512 ms
editor_typing_frame_time[100000 lines, 100 edits] (n=100): median 8.308 / p95 11.206 ms
minimap_rebuild_frame_time[100000 lines, 60 edits] (n=60): median 8.949 / p95 10.643 ms
non_ascii_editor_scroll_frame_time[100000 lines] (n=300): median 2.119 / p95 3.353 ms
range_decorations_scroll_frame_time[100000 lines, 40k decorations] (n=20): median 3.542 / p95 6.157 ms
test result: ok. 7 passed; 0 failed
```

- 预算全部满足（滚动门禁 8 ms、键入/查找/minimap 门禁 16 ms）。查找场景 median/p95 相较第 76 轮基线（6.049/12.743ms）分别改善约 **33% / 37%**；其余场景与第 76 轮同机读数处于共享桌面负载波动范围（本轮探针紧接 10m31s probe 编译后运行，minimap/装饰场景中位数偏高，p95 仍在门禁内），不宣称跨场景倍率。
- `text_lf_cache_probe` 输出：

```text
text_lf_cache_probe: 100 calls (100k lines) join_each=1.9632154s cached=17.3596ms (cached includes first rebuild)
```

阶段三提交：`perf(gpui): 缓存文档 LF 文本并优化查找热路径`；合并 `main`（`14c4694e`）并推送。

## 6. 最终门禁证据

- GPUI workspace（`cd apps/desktop-gpui`）：
  - `cargo fmt --all -- --check`：通过。
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过（EXIT=0）。
  - `cargo test --locked --workspace` ×2：`qraft-editor-gpui` lib **75 passed / 0 failed / 4 ignored**；`frame_probe` **1 passed / 0 failed / 7 ignored**；`qraft-gpui` bin **741 passed / 0 failed / 2 ignored**；两遍全绿。
- 根 workspace（仓库根）：
  - `cargo fmt --all -- --check`：通过。
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过（EXIT=0）。
  - `cargo test --workspace --locked`：**qraft-core 263 + qraft-editor 264（+1 ignored perf_probe）+ qraft-runtime 83 + qraft-tauri 85 + 集成 29 = 724 passed / 0 failed / 2 ignored**（EXIT=0）。
- Tauri 参考壳共享 locale 回归：`pnpm --dir apps/desktop-tauri exec vitest run src/en-locale-sweep.test.tsx` → **8 passed**。
- 静态门禁：`check-gpui-parity` **20/20**；`check-gpui-tools` **46/46**；`check-gpui-i18n` **2374 键 zh/en 一致、1775 处引用全部命中、硬编码 0 违规**；`gen-gpui-i18n --check` 与 `gen-gpui-about --check` 一致；`check-gpui-capability-ledger` **109 行（105/4/0，3.7%）**；`check-gpui-ledger --strict` 通过。
- 帧探针：**7/7** 通过（见 §5.1）。
- 推送：`main == origin/main`；工作区干净（临时日志不入库）。

## 7. 未完成 / 边界（如实登记）

- 架构边界保持：外部 LSP 进程、完整 WYSIWYG、媒体内嵌播放、非 Windows 视频转 GIF 仍不宣称覆盖（`CAP-02/04/09/06` 4 项降级维持）。
- 重命名符号为同文件文本级符号出现位置（跳过字符串/注释），不做跨文件/作用域类型分析；参数提示仅覆盖 ≤256KB 文档且从同文件函数声明或内建签名表解析（无跨文件/类型推断/重载切换）。
- 本轮未重建 release 便携包 / 安装器（与第 76 轮一致：源码 + 无头/帧探针回归交付；`dist/` 资产沿用上轮）；未运行真机视觉矩阵与 UIA。
- 帧探针在共享桌面负载下噪声明显（本轮 probe 编译后立即运行），非查找场景读数仅作门禁与趋势记录，不作跨负载倍率宣称。
