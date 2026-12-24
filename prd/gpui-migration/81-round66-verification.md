# GPUI 第 66 轮：端到端三阶段交付验收（2026-12-24）

> 目标：在 `apps/desktop-gpui` 按「功能对齐 → UI 优化 → 性能优化」三阶段完成与 Tauri 参考壳的新一轮
> 功能/交互/可访问性/视觉对齐与生产级交付；计划见 `prd/gpui-migration/80-round66-plan.md`。
> 版本基线：`gpui-kit 1.1.0` / `gpui 0.3.0`（crates.io 最新正式版，无更新预发布；`gpui-kit` GitHub `main`
> 最新提交 `0bcd7f8` 仅清依赖 advisory，`crates/kit/Cargo.toml` 仍为 1.1.0，无更新发布版本）。

## 0. 基线

- 主分支：`main` 起点 `83edfeb`（含 NSH 第 66 轮 Phase 2）；远端 `feat/rune-round59-fullscore` 等 3 个分支均已合入，无待合并提交。
- 基线测试：`cargo test --locked` **697 passed / 0 failed**；parity 20/20；i18n zh/en 2354 一致；能力台账 46/46（102 已实现 / 4 降级 / 0 砍掉 = 3.8%）。
- 差距审计：两路只读审计（壳层 15 条 + 工具 10 条）并实测复现 debug 版 AccessKit 重复节点断言崩溃。本轮按
  影响/风险评估落地 F1.1–F1.13；未落地项如实列入 §4。

## 1. 阶段一 · 功能对齐

| 节点 | 改动 | 验证 |
| --- | --- | --- |
| F1.1 欢迎页 a11y/焦点 ID 去重 | 复现 debug 版在 AccessKit 激活时 `Duplicate a11y node id` panic（`#1181198568702895014` = `tool-card-html_codec` 等）；根因是「最近 / 收藏 / 所有工具」复用 `tool-card-{id}`（同一工具在最近/收藏与全部列表重复渲染）。`tool_card::render` 增加分区前缀（`tool-card-recent-*` / `tool-card-favorite-*`，所有工具保持原 ID），焦点键同步区分；`welcome::tool_grid` 传分区；UIA 走查脚本种子最近/收藏并断言 Base64 出现 3 次、JSON 出现 2 次 | 新增 `welcome_recent_and_catalog_cards_have_unique_a11y_nodes`（带收藏/最近绘制并激活无障碍不 panic + 三区卡片可查）；`scripts/gpui-a11y.ps1` release 实测（见 §3.1） |
| F1.2 配置归一化保留禁用态 | `normalize_user_config` 不再把空快捷键回填默认、不再把 `max_history = 0` 改写为 100；`ShortcutBinding` 改结构级 `#[serde(default)]`，缺失字段仍按默认补齐，显式空串保持禁用语义 | 新增 `normalize_keeps_disabled_shortcuts_and_unlimited_history`（空快捷键与 0 往返、缺失字段补默认） |
| F1.3 启动语言以共享 config 为准 | `with_prefs` 先加载 `config.json`，新增 `resolved_startup_language`：`general.language` 非空优先，空则回退 `prefs.language`；设置页语言下拉下标改用解析后的 `lang` | 新增 `startup_language_prefers_shared_config` |
| F1.4 快捷键录制 Esc/Tab | 设置面板 `capture_key_down` 在录制态接管 Esc（取消录制、不关设置）与可录入键；新增临时 `QraftShortcutCapture` key context 与 `CaptureShortcutTab` / `CaptureShortcutTabPrev` 动作，录制态挂到设置面板，抢占 gpui-base Root 的 Tab 焦点切换绑定，支持录入 `Tab` / `Shift+Tab` | 新增 `shortcut_recorder_cancels_with_escape_and_records_tab`（Esc 保留设置与草稿；Tab 写入绑定） |
| F1.5 剪贴板智能检测开关收口 | 关闭检测时清理检测结果与原文并显式刷新 Content 缓存区域（建议条立即消失）；轮询改为启用时读取一次 + 窗口激活刷新，删除 1.5s 后台周期轮询（关闭态零剪贴板访问，与 Tauri focus-only 行为一致） | 新增 `disabling_smart_detection_removes_suggestion_bar`；全量测试通过 |
| F1.6 搜索替换查询 trim | `replace_global_in_file` / `replace_global` 查询统一 trim（与搜索结果匹配口径一致），替换文本保持原样 | 新增 `search_replace_trims_query_whitespace`（`" foo "` 替换为 `baz`） |
| F1.7 编辑器显示设置传播 | `set_editor_display` 改为按 `tool_views["text_editor"]` 取缓存编辑器实体（不再依赖当前工具恰为编辑器）；新增 `TextEditorView::set_display_defaults` / `ToolView::editor_set_display_defaults`，同步 `wordWrap` / `tabSize` / `insertSpaces` 及全局默认，对无 per-Tab 覆盖的 Tab 立即应用缩进 | 新增 `editor_display_defaults_reach_cached_tabs_and_new_tabs` |
| F1.8 公钥解码完整展示与逐项复制 | 删除 64 字符 `truncate_hex`；RSA 模数 / EC 点 / Ed25519 原始串完整展示并按 64 字符断行（不截断原值）；字段行新增独立复制按钮（`pk-copy-modulus` / `pk-copy-point` / `pk-copy-raw` / `pk-copy-pem` / `pk-copy-exponent`） | 新增 `wraps_long_hex_values_without_truncating`（去换行后等于原值）；全量测试通过 |
| F1.9 JSON 树推断标签 | 移植 Tauri `json-infer` 规则：http(s) URL、`#RGB[A]`/`#RRGGBB[AA]` 颜色、严格 ISO 8601 日期时间；`TreeRow` 缓存推断标签，字符串叶子行尾渲染 chip（颜色带色块），点击复制原值并阻止行折叠事件 | 新增 `infers_url_color_and_iso_datetime_without_false_positives`（含误报拒绝与颜色解析） |
| F1.10 正则命名分组与解释树折叠 | 匹配卡片新增「命名分组」徽标（`named_groups`，带区间 tooltip，复用既有 `named_groups_label` / `group_span_title`）；解释树带子节点行新增折叠/展开按钮（`collapsed_explain` 路径集合，复用 `collapse` / `expand`），折叠后隐藏子节点、保持缩进与换行 | 全量测试通过；截图走查（见 §2） |
| F1.11 Markdown 预览增强 | 解析图片 title 末尾 `=WxH`（兼容 `=300x` / `=x200` / 带说明文字，复用 Tauri 语义）；预览 `image_element` 按请求宽高渲染并受 640×360 约束；代码块新增语言行 + 复制按钮（`md-code-copy-{index}` 唯一 ID，写入剪贴板并提示） | 新增 `parses_image_size_title_variants`；截图走查确认 `=120x60` 图片按 120×60 渲染、代码块复制按钮可见 |
| F1.12 文本比较内联折叠 | `TextCompareView` 新增 `inline_fold` 状态与工具栏开关（复用 `tools.text_compare.inline_fold`）；`fold_inline_lines` 将长 Equal 段收敛为上下文 2 行 + 折叠占位行（隐藏行数），短段保持原样；切换并排/行内/选项时重建 | 新增 `inline_fold_collapses_long_equal_runs_and_keeps_context` |
| F1.13 文件路由与编辑器细节 | `.mdx` 归入 Markdown 编辑器；文本编辑器标题栏「视图」菜单补 per-Tab 自动换行开关（`ToolView::editor_toggle_word_wrap` → 更新 `tab.word_wrap`、`set_soft_wrap` 并标脏工作区持久化；复用 `chrome.editor_menu.word_wrap`） | 新增 `mdx_files_route_to_markdown_editor` 与 word-wrap 断言（在 `editor_display_defaults_reach_cached_tabs_and_new_tabs` 中验证切换）；全量测试通过 |

> F1.11 的「预览链接点击打开 / `#anchor` 跳转」未在本轮落地（为避免引入段落 flex 重排风险），如实列入 §4。

阶段一门禁：`cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、
`cargo test --locked` **708 passed / 0 failed**（阶段一后）、根 workspace fmt/clippy/test（261 + 83 + 85 等）通过；
`check-gpui-parity --release` 20/20、`check-gpui-i18n` 通过、`check-gpui-capability-ledger` 通过；提交 `1ca9864` 合并推送。

## 2. 阶段二 · UI 优化

- **字号档位真正生效**：全仓 54 个文件 **532 处** 数值字号 `text_size(px(N))` 统一转为 rem 基准
  `text_size(gpui::rems(N / 15.0))`（标准档渲染像素不变；`15/15` 归一为 `rems(1.0)` 避免 `eq_op`），由根插件
  `window.rem_size = 15 × scale` 驱动 5 档字号（小 0.875 / 标准 1 / 大 1.125 / 特大 1.25 / 超大 1.375）缩放；
  动态编辑器字号保持绝对像素。
- **UI 字体族应用与默认重置**：`root_plugin::ProductSurface::style` 把 `Theme.font_family` 写入根表面文本样式，
  侧栏 / 欢迎 / 设置 / 工具标签跟随设置；`apply_typography` 首次调用记录默认 UI/代码字体族，选「默认」时恢复
  而不是残留上一次选择（含 mono 字体）。
- **窄窗 + 大字号标题栏换行**：`config::pane_header` 由固定 `h(26px)` 改为 `min_h(26px)` + `flex_wrap`，标题
  `min_w(32px) + flex_1 + truncate`；标准字号下仍为 26px 单行，xxlarge + 960 窄窗下动作换行，标题不再被挤成 0 宽、
  动作不再被裁切（JSON 格式化器 xxlarge 960 复测：输入/输出标题恢复可见，复制动作落到第二行）。
- **设置页大字号可滚动**：设置内容区本身 `overflow_y_scroll`，xxlarge 下保存/重置按钮可通过滚动到达（视觉走查确认）。
- **视觉走查**：新建 `dist/visual/r66-capture.ps1`（本地证据，不入库）覆盖 welcome / settings-general / settings-font /
  json_formatter / regex_tester / markdown_editor / text_compare × 1200×800 / 960×640 × standard/xxlarge 共 21 张，
  目检确认：
  - xxlarge 960 welcome 单列、收藏/最近/全部工具三区完整；xxlarge 1200 双列布局正常；
  - UI 字体 `Consolas` 全局生效（中文回退正常，文字列不破版）；
  - Regex 命名分组徽标与解释树折叠箭头可见；Markdown 代码块复制按钮、`=120x60` 图片尺寸与表格渲染正常；
  - 标准档 JSON 标题栏仍为 26px 单行（未回归）。

阶段二门禁：`cargo fmt --all -- --check`、`clippy -D warnings`、`cargo test --locked` **709 passed / 0 failed**
（新增 `ui_font_family_applies_to_theme_and_resets_to_default`），parity 20/20、i18n、ledger 通过；提交 `c860f91` 合并推送。

## 3. 阶段三 · 性能优化与生产交付

- **剪贴板唤醒收敛**（F1.5）：删除智能检测 1.5s 后台轮询，改启用时单次读取 + 窗口激活刷新，空闲态无周期唤醒、
  关闭态零剪贴板访问（与 Tauri focus-only 一致）。
- **JSON 树渲染热路径**：
  - 树缓存键由「每帧对整段输出重算 xxHash 式 `DefaultHasher`」改为 `SharedString` 分配指针 + 长度（O(1) 命中），
    缓存持有输出串保证地址不复用，避免大输出每次渲染 O(n) 哈希；
  - `TreeRow` 的 `path` / `key` / `value` / `raw` / 推断原文改为 `SharedString`，缓存内只构造一次，渲染期克隆仅为
    引用计数递增；
  - 树行 5 类元素 ID（行 / 隐藏行 / 复制路径 / 复制值 / 推断 chip）从 `format!` 字符串改为 `(&'static str, usize)`
    复合 ID，消除每行每帧的堆分配。
- **动效/交互**：本轮未新增绕过 reduced-motion 的动画；新增折叠占位行/按钮均为静态样式，保留既有
  `cx.reduce_motion()` 分支；剪贴板轮询去除后空闲唤醒减少。

### 3.1 实测结果

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check`（GPUI + 根） | 通过 |
| `cargo clippy --all-targets --locked -- -D warnings`（GPUI） | 通过 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`（根） | 通过 |
| `cargo test --locked`（GPUI） | ****709 passed / 0 failed ×2**（22.03s / 21.60s）** |
| `cargo test --workspace --locked`（根） | 全部通过（261 / 83 / 85 及各集成与文档测试，0 failed） |
| `node scripts/check-gpui-parity.mjs --release` | **20/20** |
| `node scripts/check-gpui-i18n.mjs` | zh 2354 键 / en 2354 键一致 · 源码静态引用 1751 处全部命中 · 硬编码 0 违规 — 通过 |
| `node scripts/check-gpui-capability-ledger.mjs` | 46/46 · 106 行 · 102 已实现 / 4 降级 / 0 砍掉 = 3.8% — 通过 |
| `node scripts/check-gpui-installer.mjs` | 40 个扩展名一致 — OK |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态一致） |
| release 构建（`cargo build --release --bin qraft-gpui --locked`） | 完成（12m38s）；exe **71,278,080 B（67.98 MiB）** |
| 便携 zip / Setup / SBOM / SHA256SUMS | 便携 zip **25,327,146 B（24.15 MiB，sha256 885b00b5…86fbfa）**；Setup **18,350,191 B（17.50 MiB，sha256 56666833…bd8bfd）**；SBOM **363,957 B / 1052 组件**（sha256 92d15653…b2269f）；`dist/gpui-r66-release/` 3 项 SHA256SUMS |
| `check-gpui-release-assets.mjs --dir dist/gpui-r66-release --version 0.3.8` | 通过（3/3 哈希一致） |
| `check-gpui-budgets.mjs --exe … --zip … --installer … --strict` | 通过（exe 71.28≤90MB / zip 25.33≤32MB / installer 18.35≤24MB） |
| 冒烟（`gpui-smoke.ps1`，46 工具） | **TOTAL 46 FAIL 0 ×2** |
| 启动 / RSS / 空闲 CPU（`gpui-perf.ps1 -Rounds 3 -IdleSeconds 10`） | external 298/219/237ms（中位 **237ms**）、firstFrame 256/260/259ms（中位 **259ms**）、RSS 76.6/76.7/76.8MB（中位 **76.7MB**）、空闲 CPU 0.47/0/0.31%（中位 **0.31%**）；首帧/RSS/CPU 预算全通过，RSS 达 ≤80MB 目标；首帧中位较第 65 轮 342ms 下降（`dist/perf-2026-12-24-gpui-r66.json`） |
| 长会话 3 轮（12 工具 × 3） | **36/36** 切换完成；baseline 76.98MB → steady 131.75MB → final 136.16MB / peak 141.91MB，steadyGrowth **3.3%** ≤20% — passed（`dist/gpui-long-session-r66.json`） |
| UIA 走查（`gpui-a11y.ps1`，含最近/收藏种子） | **nodes=69 / interactive=68 / unnamedInteractive=0 / passed=True**；`base64Cards=4`（最近/收藏/所有工具 3 张卡 + 侧栏收藏行）、`jsonCards=2`（最近/所有工具）——重复工具卡节点全部保留在真实 UIA 树（`dist/gpui-a11y-r66.json`） |
| 视觉矩阵（`run-visual-matrix.ps1 -Shell gpui`） | 6 张截图非空（welcome/editor/pdf × 100%/80%，`dist/visual/r66-matrix/`）；另有 21 张 standard/xxlarge 走查图与截图脚本 `dist/visual/r66-capture.ps1`（本地 `dist/visual/r66/`，不入库） |

阶段三门禁：同阶段一 + 预算/资产/冒烟/性能/长会话/UIA/视觉；提交 `9441639` 合并推送，验收文档合并后推送。

## 4. 遗留边界（不伪装完成）

- 本轮未落地的审计项（保留在后续轮次，不改变现有功能可用性）：
  - 全工具语言切换保留状态（需为 34 个含占位符的工具视图补 relocalize，当前文档/编辑器 6 类工具保留，其余轻量工具重建）；
  - 全局搜索工具区块锚点滚动（148 个锚点已生成但未落到工具视图定位）；
  - Markdown 预览链接点击 / `#anchor` 跳转、脚注渲染、图片灯箱/缩放、打印 / 导出 PDF；
  - 文本编辑器 Markdown 分屏/预览模式、可编辑文件比较、完整 TipTap 级 WYSIWYG；
  - 外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF（能力台账既有 4 项降级不变）。
- 外部 gate 仍 BLOCKED：NVDA 真机、Microsoft 拼音真机组合输入走查、Windows Authenticode、macOS 公证、
  非 Windows 真机发布资产（`check-three-shell-external.mjs` 登记 13 项）。
- 仅 Windows x64 实测发布；macOS/Linux 由源码与 CI 矩阵覆盖。
