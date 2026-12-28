# 第 77 轮：desktop-gpui 最新 GPUI Kit 升级 + 功能 / UI / 性能三阶段全流程计划（2026-12-29）

> 基线：`main` @ `61137bac`（已 `git fetch`，`main == origin/main`，本地无其他分支可合并，工作区干净）
> 技术栈：crates.io 最新稳定 `gpui-kit 1.2.0`（2026-12-28 发布）/ `gpui-base 1.2.0` / `gpui-component 1.2.0` / `gpui-kit-assets 1.2.0` / GPUI Fast `0.1.25` / 官方 `gpui 0.3.0`；`vendor/ratex-gpui` 同步改接 `gpui-fast =0.1.25`。
> 流程：阶段零（栈升级）→ 阶段一（功能对齐）→ 阶段二（UI 优化）→ 阶段三（性能优化）→ 收口；每个独立大步骤完成后立即提交、`--no-ff` 合并 `main` 并推送 `origin/main`，主分支始终可编译可测试。
> 基准参考：以冻结的 `apps/desktop-tauri`（Tauri v2 + React 参考壳）为功能唯一基准；页面布局参考其信息架构，视觉沿用 desktop-gpui 现有 Linear 设计语言，不引入风格偏离。

## 0. 基线证据（2026-12-29）

- 升级前：`gpui-kit 1.1.0` / GPUI Fast `0.1.24` / 官方 `gpui 0.3.0`；`cd apps/desktop-gpui && cargo test --locked` → **733 passed / 0 failed / 2 ignored**。
- 升级后：`cargo check --all-targets --locked` 通过；`cargo test --locked` → **733 passed / 0 failed / 2 ignored**；`cargo fmt --all -- --check` 通过；`check-gpui-parity` **20/20**。
- 1.2.0 无公开 API 移除/变更（官方声明 1.1 代码无需改动），需核对的行为差异：`Switch` 随 rem 缩放、`input::Rename` 动作名冲突、`AlertDialog` 主按钮聚焦、`EditorState` 括号配对高亮、菜单默认高亮选中项、`Alt/F10` 进入 AppMenuBar 等；已核对本壳无 `Rename` 动作冲突、未使用 `AlertDialog` / `AppMenuBar` / `DataTable`。
- 静态门禁基线：`check-gpui-tools` 46/46、`check-gpui-i18n` 2362 键 0 违规、能力台账 108 行（104 已实现 / 4 降级 / 0 砍掉，3.7%）、`check-gpui-ledger --strict` 通过。
- 第 76 轮遗留：`text_editor` 编辑工作区 chrome 可访问性（U1.5）；`TOOL-text_editor-020` Markdown 三视图已在第 76 轮落地但台账仍记「砍掉(CAP-04)」。

## 1. 阶段零 · 最新 GPUI Kit 栈升级（已完成）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| U0.1 依赖升级 | `apps/desktop-gpui/Cargo.toml` 与 `crates/qraft-editor-gpui/Cargo.toml` 的 `gpui-kit` 钉 `=1.2.0`；`vendor/ratex-gpui` 改接 `gpui-fast =0.1.25`；`Cargo.lock` 锁定 `gpui-kit 1.2.0` / `gpui-base 1.2.0` / `gpui-component 1.2.0` / `gpui-fast 0.1.25` / 官方 `gpui 0.3.0`，无 `gpui-pre` | `cargo check --all-targets --locked`、`cargo test --locked` 全绿 |
| U0.2 版本口径 | About 框架标签 `GPUI (gpui-kit 1.2)`；`scripts/check-gpui-parity.mjs` 锁版契约同步为 1.2.0 / GPUI Fast 0.1.25 | `check-gpui-parity` 20/20 |
| U0.3 行为差异核对 | 核对 1.2.0「Upgrading from 1.1」清单在本壳的适用性并记录 | 全量测试 733 通过；核对结论写入验收文档 |

阶段零提交：`chore(gpui): 升级 gpui-kit 至 1.2.0 与 GPUI Fast 0.1.25`；合并 `main` 并推送。

## 2. 阶段一 · 功能对齐（约 60 分钟）

以 Tauri 参考壳的 Monaco 编辑器行为为基准，补齐本壳自定义编辑器（`qraft-editor-gpui`）尚缺的两项标准编辑器能力，并同步能力台账。

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| F1.1 编辑器 F2 重命名符号 | `logic/lang_service.rs` 新增 `rename_plan(text, byte, language) -> Option<RenamePlan>`：取光标处标识符、拒绝语言关键字与纯数字标识符、扫描全文同词标识符出现并跳过字符串/注释区间；`text_editor` 新增 `Picker::RenameSymbol`（F2 打开、预填原名、Enter 应用为**单次撤销的原子编辑**、Esc 取消、非标识符位置给出状态提示）；`qraft-editor-gpui` 暴露原子多区间替换 API（复用 `qraft_editor::Replace` + `apply_edits`，进入共享撤销栈） | 单测：多行同词、跳过字符串/注释、关键字拒绝、非法新名/同名校验、返回 None 场景；交互测试：F2 → 浮层预填 → Enter 全量重命名 → Ctrl+Z 一次撤销恢复；F12 定义跳转保持原样 |
| F1.2 编辑器参数提示（Signature Help） | `logic/lang_service.rs` 新增 `signature_help(text, byte, language) -> Option<SignatureHelp>`：从光标回溯未闭 `(` 识别被调函数名，解析文档内函数声明参数（Rust/JS-TS/Python/Go/Java/C 风格）并按顶层逗号计算活动参数，未在文档找到时查内建函数签名表；`qraft-editor-gpui` 新增 `SignatureHelp` 状态与画布浮层（`set_signature_help` / `clear_signature_help`，定位与 hover 浮层同构，活动参数主色加粗、等宽签名）；`text_editor` 在输入 `(` / `,` 后自动计算显示，Esc、离开调用范围或切换 Tab 清除 | 单测：Rust/JS/Python 声明解析（泛型、默认值）、活动参数随逗号变化、嵌套括号内不回退、无调用上下文/未知函数返回 None；组件测试：浮层渲染、活动参数高亮、`clear_signature_help` 清除；宿主交互测试：输入 `foo(` 出现提示、Esc 收起 |
| F1.3 能力台账与文档对齐 | `01c-tools-1.md` 的 `TOOL-text_editor-020` Markdown 三视图改记已实现（第 76 轮落地）；`71-capability-ledger.md` 增加「重命名符号 / 参数提示」能力行；`04-capability-decision-table.md`、`42-parity-report.md`、`PORTABLE-README.md`、`docs/three-shell-comparison.md` 框架口径更新为 `gpui-kit 1.2.0` / GPUI Fast `0.1.25` | `check-gpui-parity` 20/20、`check-gpui-tools` 46/46、`check-gpui-capability-ledger`、`check-gpui-ledger --strict` 通过 |
| F1.4 键位与菜单对齐 | F2 绑定到 `EditorRenameSymbol`（`EDITOR_KEY_CONTEXT` 与 `Input && mode == editor`），`command_for_keystroke` 同步 F2；Tab 右键菜单增补「重命名符号」（打开同一浮层） | 键位单测；谱系与既有编辑器快捷键无冲突 |

阶段一提交：`feat(gpui): 补齐编辑器重命名符号与参数提示`；合并 `main` 并推送。

## 3. 阶段二 · UI 优化（约 40 分钟）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| U1.1 编辑器工作区 chrome 可访问性（第 76 轮 U1.5 遗留） | 编辑器 Tab 项与左栏「打开的编辑器」行补稳定 `accessibility_id`、`TabList`/`Tab` + `aria_selected`、焦点环与 Enter/Space 键盘激活；状态栏控件（语言 / 编码 / EOL / 缩进 / 折叠等）稳定 id + `aria_label` + 焦点环 | 交互测试断言可访问属性与键盘激活路径 |
| U1.2 重命名与参数提示浮层视觉 | 沿用 Linear 设计语言：popover 底 / 1px 描边 / 阴影、等宽签名文本、当前参数主色加粗、muted 辅助文案；与 hover / completion 浮层视觉常量一致；减少动效下无动画 | 组件测试断言活动参数样式与浮层结构；视觉常量与 hover 浮层一致 |
| U1.3 1.2.0 行为差异视觉回归 | 核对 `Switch` 随 rem 缩放的设置页开关尺寸/对齐（大字号档位下不溢出）、`Input` 占位省略与键盘可达 | 设置页相关测试全绿；`cargo test` 全量通过 |

阶段二提交：`style(gpui): 打磨编辑器工作区可访问性与编辑器浮层`；合并 `main` 并推送。

## 4. 阶段三 · 性能优化（约 40 分钟）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1.1 `TextDocument::text_lf()` 缓存 | `TextDocument` 增加 LF 文本缓存（`text_lf` 首次按行拼接后缓存；`invalidate_line_index` 时清除），消除查找 / 选区文本 / 分词路径每次整篇 join 与分配 | 单测：缓存文本与 `lines.join` 等价、直接改行后失效重建、重复调用零拷贝（指针相同）；`crates/qraft-editor` 全量测试 |
| P1.2 查找匹配热路径 | `qraft-editor-gpui` 查找状态缓存已编译正则（查询 / 选项未变时复用），避免每次按键重新 `RegexBuilder` 编译；匹配仍按文档版本/查询修订重算 | 单测：缓存命中与失效、结果等价；`find` 相关既有测试全绿 |
| P1.3 前后实测 | 新增 `text_lf` 与查找热路径计时（忽略用例）记录前后读数；复跑编辑器帧探针 7 场景 | 滚动 ≤8ms、键入/查找/minimap ≤16ms 门限内；记录实测倍率（不虚构） |

阶段三提交：`perf(gpui): 缓存文档 LF 文本并优化查找热路径`；合并 `main` 并推送。

## 5. 收口门禁

- GPUI workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --locked` ×2。
- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（改动 `crates/qraft-editor`）。
- Tauri 参考壳共享 locale 回归：`pnpm --dir apps/desktop-tauri exec vitest run src/en-locale-sweep.test.tsx`。
- 静态门禁：`check-gpui-parity`、`check-gpui-tools`、`check-gpui-i18n`、`gen-gpui-i18n --check`、`gen-gpui-about --check`、`check-gpui-capability-ledger`、`check-gpui-ledger --strict`。
- 帧探针：`cargo test --profile probe -p qraft-editor-gpui --test frame_probe --offline -- --ignored --nocapture --test-threads=1` 7/7。
- 验收文档：`prd/gpui-migration/101-round77-verification.md` 落盘；`main == origin/main` 且工作区干净（临时日志不入库）。

## 6. 边界

- 仅改 `apps/desktop-gpui`（含 `crates/qraft-editor-gpui`）、`crates/qraft-editor`、`vendor/ratex-gpui`、共享双语源与生成物、`scripts/check-gpui-parity.mjs` 与 `prd/gpui-migration` / `docs` 相关文档；不改 Tauri / Rune / NSH / mobile-cmp 业务代码。
- 不改 `toolId`、`config.json`、`history.jsonl` 等已发布契约；不新增网络访问。
- 架构边界保持：外部 LSP、完整 WYSIWYG、媒体内嵌播放、非 Windows 视频转 GIF 仍不宣称覆盖。
