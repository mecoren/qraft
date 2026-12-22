# Rune 第 58 轮验收记录（最新 rune 技术栈 · 功能对齐 → UI 优化 → 性能优化 · 生产交付）

> 2026-12-22 · 基线 `main @ 96a9090` → 交付 `main`（功能提交 `5d02e49`、`76bf812`、`74cd8bd`、`c24da87`、`2af95ed`、`29e2a5d`，文档回填见最终提交）
> 计划：`prd/rune-migration/57-round58-e2e-delivery-plan.md`
> 范围：`apps/desktop-rune`、对齐报告、README、验收记录、账本。

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 最新技术栈 | rune / rune-kit 快照升级到上游 `dev` 最新 `9c801146bf1fea6c7742718566d84a1931efaecf`（2026-12-22 09:01 +1100）；`fetch-rune-snapshot.sh --check` commit 与 lock sha256 `b60b184d326b36d35c06184cd1ba9e3850265bb608f4f01445e7130fdb1f2315` 一致；`cargo check --all-targets` 通过（2m16s） |
| 功能对齐 | 46/46 工具分发、46/46 README 快捷键、release 23/23 parity 通过；补齐 Markdown 源码查找/替换、Markdown 外部修改轮询与保存冲突三选处理、文本编辑器词级补全 |
| UI 优化 | 新增 `markdown-find` / `markdown-external` / `markdown-conflict` / `editor-completion` 场景（共 69 个）；1200×800 **69/69** + 800×600 **69/69** 共 **138/138** 非空；窄窗冲突条单行完整、无溢出遮挡 |
| 性能优化 | Markdown 大纲与字数统计按 `(标签 id, TextEdit revision, 长度)` 缓存，避免每帧全量解析；外部修改 2s 节流、自动保存 800ms 节流；查找/补全按需计算；真窗 3 轮 external 中位 **60ms** / firstFrame 中位 **30.6ms** / RSS 中位 **71.56MB** / 空闲 CPU **0%** |
| 门禁 | `bash scripts/check.sh` 连续两次全绿：**613 passed / 0 failed / 2 ignored**（9.34s / 9.65s）；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings` 均通过（含在 `check.sh`）；`check-rune-parity --release --write`：`tools 46/46 · versions 0.3.8 · shortcuts 46/46 · todo 0 · release 23/23 — 通过`；`release.mjs --check` 通过；`check-rune-installer.mjs` OK（40 扩展名 / ProgID `Qraft.Rune` / exe `qraft-rune.exe`） |
| 构建与便携包 | `cargo build --release --locked --no-default-features` 退出 0（2026-12-22 07:25–07:54，**29m26s**，fat LTO）；`qraft-rune.exe` **78,819,840 B（75.17 MiB）**，sha256 `d65c5b1eeabe918a8363aa711b8345bd9e560f4e8c44ed9a3b4adec59fd3b388`，FileVersion 0.3.8；便携 zip **约 31.75MB（30.28 MiB ≤31 MiB 软目标）**；NSIS Setup **23,718,428 B（22.62 MiB ≤24MB）**；SBOM **526 组件**；`verify-portable --require-clean` **5/5 OK**（最终 SHA-256 见 `dist/*.sha256`） |
| 真窗性能 | 3 轮（release exe，空闲 10s，`dist/perf-2026-12-22-rune.json`，负载 4%→12%）：external 163 / 60 / 60 ms（中位 **60ms**）、firstFrame 25.3 / 33.5 / 30.6 ms（中位 **30.6ms** ≤550ms）、RSS 71.56 / 71.56 / 71.67 MB（中位 **71.56MB** ≤100MB）、idle CPU **0%**（≤1%）、单进程；预算全过 |

## 2. 阶段一 · 功能对齐（Tauri 唯一基准）

### 2.1 本轮补齐 / 强化

| 项 | 改动 | 验收 |
| --- | --- | --- |
| Markdown 源码查找/替换 | `markdown_find` 复用 `FindOptions`；匹配/步进/替换纯函数支持 Aa、整词、正则、替换开关、当前/总数、上一个/下一个、全部替换与 `$1`/`${name}` 捕获组；源码匹配全文底色高亮与当前匹配强调；`Ctrl+F` 打开（预览/富文本切分屏）、Enter/Shift+Enter 步进、Esc 关闭并归还源码焦点；Markdown 编辑入口改用 `replace_text_recorded` 记录撤销与修订 | 新增 `markdown_find_matches_step_replace_and_supports_regex_captures`、`markdown_open_find_switches_preview_and_rich_to_split`、`markdown_find_shortcut_opens_bar_and_escape_closes` 通过 |
| Markdown 外部修改与保存冲突 | 2s 节流轮询有路径标签的磁盘 mtime/内容（>8MB 只比较 mtime），外部改写标记标签并在标签条显示警示图标；活动标签外部修改条（重新载入 / 保留本地）；保存冲突条（覆盖保存 / 重新载入 / 取消），覆盖后继续保存并关闭流程；重载/保存成功/取消清理冲突与挂起关闭态 | 新增 `markdown_external_poll_reload_and_keep_local`、`markdown_save_conflict_overwrites_or_reloads`、`markdown_external_and_conflict_banners_render_actions`（含 800×600 几何断言）通过 |
| 文本编辑器词级补全 | `word_completions` / `completion_prefix_at` 纯函数（Unicode 字母数字/下划线、前缀 ≥2、去重、按长度再字典序、上限 50、大文件 ±10 万字符窗口）；`Ctrl+Space` 或工具栏触发；补全条水平滚动，上/下/Shift+Tab 选择、Enter/Tab 接受、Esc 关闭、输入后刷新；大文件只读禁用；接受/关闭归还编辑器焦点 | 新增 `word_completions_prefix_sort_limit_and_unicode_boundaries`、`completion_accepts_selected_candidate_and_replaces_prefix`、`editor_completion_bar_accepts_candidates_with_keyboard` 通过 |
| 承接既有对齐 | 46 工具、Markdown 多文档/富文本/图片灯箱/窄栏、PDF 搜索/表单/标注、Office 编辑/导出、全局搜索捕获组替换、时间戳自动识别、图片元数据预览、历史设置等第 57 轮能力保持通过 | `check-rune-parity --release` 46/46 tools、46/46 shortcuts、release 23/23；`check.sh` 613 passed |

### 2.2 Tauri 基准复核结论

- **本轮补齐**：Markdown 源码查找/替换（对齐 Tauri 源码 Monaco 查找替换能力）、外部修改提示与保存冲突三选处理（对齐 Tauri `FileModifiedDialog` 语义）、文本编辑器词级补全（对齐 Tauri Monaco 基础建议与 GPUI/NSH 词级补全）。
- **仍为书面边界（未冒充完成）**：完整 Office 版式还原、完整 TipTap 级 WYSIWYG、编辑器语义补全/LSP/hover/吸顶/参考线、预览内直接高亮查找（Rune `Ctrl+F` 自动切分屏定位源码命中）、PDF 缩略图/CMap·CJK/表单外观流、NVDA/IME 真机、Windows 签名/公证与 macOS/Linux 发布（外部 gate）。

## 3. 阶段二 · UI 优化

- 新控件统一 Linear token 与紧凑尺寸：查找/替换条两行（查询行 + 替换行）、外部修改/冲突条 34px 高圆角提示条、编辑器补全条 32px 高。
- 窄窗 800×600 复核：冲突条说明缩短为 `保存冲突：{标题}`，完整说明经 `help` 悬浮显示，三按钮（覆盖保存 / 重新载入 / 取消）单行完整；查找条两行 + 按钮完整显示；补全条候选水平滚动；冲突/外部修改标签显示警示图标。
- 交互：新控件 hover/press/hover_motion；关闭查找/补全与接受候选后焦点回到编辑器；`role=alert` / `listbox` / `checked` / `label` 语义补齐；Esc 分层（先关查找/补全，再关浮层）。
- 场景与截图矩阵（逐场景隔离 `QRAFT_RUNE_DATA_DIR`，`--settle`，PDF/Office 使用 `dist/visual/fixtures/visual-sample.pdf` 与 `apps/desktop-nsh/assets/fixtures/sample.docx`，`markdown-math` 加 `--realtime`）：
  - 1200×800：**69/69** 非空；
  - 800×600：**69/69** 非空；
  - 合计 **138/138**，体积 61,578–593,776 B（均值 223,907 B）；人工核对 `markdown-find`、`markdown-external`、`markdown-conflict`、`editor-completion` 及 `editor`/`markdown`/`office`/`pdf` 窄窗截图无溢出/遮挡。

## 4. 阶段三 · 性能优化

- **Markdown 派生指标缓存**：`MarkdownDerived` 以 `(标签 id, TextEdit content_revision, 长度)` 为键缓存大纲与字数统计；大纲栏/状态栏不再每帧全量扫描文档；富文本同步、标签恢复、磁盘重载、清空等替换 `TextEdit` 路径显式失效；新增同修订复用与同长度改写失效回归（`markdown_derived_cache_reuses_and_invalidates_on_revision`）。
- **轮询节流**：Markdown 外部修改轮询 2s、自动保存轮询 800ms（干净态推进节拍不每帧哈希）；仅在 Markdown 工具页且无浮层时执行外部修改轮询；Markdown 文本编辑入口统一走 `replace_text_recorded`，保留撤销并正确推进修订号。
- **按需计算**：Markdown 查找匹配与高亮仅在查找条开启且查询非空时计算；文档 >1.5MB 不生成高亮/语法 spans；编辑器词级补全仅按 `Ctrl+Space`/工具栏触发（输入后刷新），大文件仅扫描窗口，补全未开启时零开销。
- **无头指标（debug，1200×800，`--settle`）**：`markdown` 290 布局节点 / 429 字形（first frame 471.86ms）；`markdown-find` 308 / 420（501.40ms）；`editor` 307 / 189（422.57ms）；`editor-completion` 319 / 198（413.77ms）；welcome 维持 523 / 880。
- **真窗性能（release exe，`three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`，隔离 `%TEMP%\qraft-rune-perf-data`）**：
  - 系统负载 before 4% → after 12%（`dist/perf-2026-12-22-rune.json`；早期采样受并行负载/首扫影响作废，定稿为清理隔离数据后的安静窗口 3 轮）；
  - external 163 / 60 / 60 ms（中位 **60ms**）；
  - firstFrame 25.3 / 33.5 / 30.6 ms（中位 **30.6ms**，≤550ms 门禁）；
  - RSS 71.56 / 71.56 / 71.67 MB（中位 **71.56MB**，≤100MB 门禁）；
  - idle CPU 0 / 0 / 0%（**0%**，≤1% 门禁），单进程。

## 5. 交付（D1）

- 门禁：`check.sh` ×2 **613 passed / 0 failed / 2 ignored**（9.34s / 9.65s）；`check-rune-parity --release --write` 通过（报告 `prd/rune-migration/parity-report.md`）；`release.mjs --check` 通过；`check-rune-installer.mjs` OK。
- 截图：69 场景 ×1200×800 + 69 场景 ×800×600 = **138/138** 非空（见 §3）；截图留在本地 `%TEMP%`，不提交仓库。
- Release 构建：`cargo build --release --locked --no-default-features` 退出 0（29m26s）；`qraft-rune.exe` **78,819,840 B / 75.17 MiB**，sha256 `d65c5b1eeabe918a8363aa711b8345bd9e560f4e8c44ed9a3b4adec59fd3b388`，FileVersion 0.3.8；`fetch-rune-snapshot.sh --check`：`9c801146bf` + lock sha `b60b184d…`。
- 便携包：`scripts/package.mjs` 生成 `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **约 31.75MB（30.28 MiB ≤31 MiB 软目标）**（exe + README + VERSION.txt + SBOM 526 组件）+ `.sha256`；`verify-portable.mjs --require-clean` **5/5 OK**（SHA-256 / 条目 4/4 / FileVersion / VERSION / SBOM serial 全通过，最终 SHA-256 见 `dist/*.sha256`）；`package-installer.ps1 -Makensis <NSIS 3.11>` 重建 `dist/Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe` **23,718,428 B（22.62 MiB ≤24MB）** + `.sha256`；`check-rune-installer.mjs` OK。
- 最终状态：`main == origin/main` 且工作区干净（见最终交付回复/账本）。

## 6. 已知边界与遗留（如实登记）

- 既有上游/外部边界（不因本轮改变）：完整 Office 版式还原、完整 TipTap WYSIWYG、编辑器语义补全/LSP/hover/吸顶/参考线、预览内直接高亮查找、PDF 缩略图/CMap·CJK/表单外观流、NVDA/IME 真机、Windows 签名/公证与 macOS/Linux 发布。
- 视频转 GIF 依赖 Windows Media Foundation；非 Windows 明确报错。
- 本轮新增的业务边界：Markdown 查找仅覆盖源码（预览内高亮不做，`Ctrl+F` 切分屏后定位源码命中）；Markdown 外部修改轮询对大文件（>8MB）仅比较 mtime；词级补全非语义补全，不接 LSP；便携 zip 仍在 ≤31MiB 软目标内（30.28MiB），Setup 22.62MiB ≤24MB。
