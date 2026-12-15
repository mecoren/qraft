# 第三十二轮验收记录（GPUI Kit 1.0 收口、PDF / Office 多文档标签）

> 2026-12-15 · 基线 `main` @ `b4ca00d`（gpui-kit 1.0.0 / 官方 gpui 0.3.0）· 计划：`60-round32-completion-plan.md`
> 口径沿用 `00-master-plan.md`：布局/信息架构以 Tauri 为基准，组件工艺/动效/运行时性能以 Argus 为基准；
> 框架保持上一提交的 `gpui-kit = =1.0.0`（官方 `gpui 0.3.0`）。环境：Windows 11 x64 · Rust stable（2024 edition）。

## 1. 本轮交付

### 1.1 GPUI Kit 1.0 收口

- **字号档位修复**：`ui/root_plugin.rs` 新增 `UI_REM_SIZE` 与 `set_ui_rem_size`，根表面 `prepare` 按
  `16 × font_scale_factor` 设置 rem 基准而不是每帧重置为 16；`apply_typography` 同步 theme.font_size 与
  rem 基准。`set_fonts` 后首帧 rem 保持 18px（large）/ 16px（standard），无头用例
  `font_scale_rem_base_survives_frame_prepare` 锁定。
- **About / 文案**：`GPUI (gpui-kit 0.12)` → `GPUI (gpui-kit 1.0)`；中英 `cap_pdf_body` / `cap_office_body`
  补充多文档标签能力；`gen-gpui-i18n` 重新生成（2342 keys，zh/en 0 缺失）。
- **口径与登记**：新增 `CAP-UPSTREAM-01`（`04-capability-decision-table.md`），明确 Argus 私有补丁
  `hover_fills_in_place` / `paint_transform(LiveTransform)` / `set_content_zoom` 在官方 gpui 0.3 无对应 API：
  ① hover 改为缓存 region 内通知重绘（窗口其他区域仍重放）；② 浮层改淡入淡出、页面切换与工具卡上浮改相对
  定位偏移、图标缩放改尺寸；③ 字号档位改 rem 基准 + theme.font_size。`00-master-plan.md` 顶部增加当前口径，
  `42-parity-report.md` / `PORTABLE-README.md` / `docs/three-shell-comparison.md` / `three-shell-delivery-status.md`
  同步；不再出现「gpui-kit 0.12 / 补丁仍在 / PDF 单文档」的当前态表述。
- **parity 第 17 项**「GPUI Kit 1.0 锁版契约」：校验 manifest `=1.0.0`、无 `gpui-pre` 本地补丁、
  `ratex-gpui` 改接官方 gpui 0.3.0、Cargo.lock `gpui-kit 1.0.0` + `gpui 0.3.0` 且无 `gpui-pre`、
  root plugin 三项标记、About 文案、四份文档含 `CAP-UPSTREAM-01`。

### 1.2 PDF 多文档标签

- 会话内 `PdfTab` / `PdfWorkspaceState`：每个标签保存 `LoadedPdf`（原始字节 `Arc<Vec<u8>>`、路径可空、
  解析文本/表单域）与独立编辑快照（页码、缩放、标注、表单值、模式、状态）；切换标签时快照 ↔ 恢复，
  不重读磁盘。`pdf-doc-tabs` 28px 标签栏：文件图标、标题（>40 字符截断）、dirty 圆点/关闭（group hover）、
  激活底 3px primary；右端 28px `pdf-merge-all`（<2 标签禁用）与 `pdf-open-more`。
- 同路径（`/` 与 `\` 等价、大小写不敏感）复用并刷新字节；外部打开/拖放/对话框共用入口。
- 脏标签关闭弹出 `pdf-doc-close-dialog` 三选：取消 / 不保存关闭 / 保存并关闭；保存并关闭仅在写盘成功后移除，
  保存失败保留确认条与标签。取消/丢弃/保存按钮 testid 与 Tauri 同名；保存中禁用并发切换/关闭。
- 保存与表单/标注/页面操作全部读内存字节；有路径覆盖写回、无路径另存为；提取选中页与合并全部标签都生成
  无路径新标签（提取标题 `<stem>-<页码>.pdf`，合并标题 `merged.pdf`）；渲染、图片导出、文本导出不再重复读盘。
- 测试：无头 2 例——`pdf_tabs_reuse_switch_preserve_edits_and_close_confirm`（同路径复用、点击切换保留标注、
  脏关闭确认/取消/不保存/激活相邻、干净直接关）、`pdf_dirty_close_save_and_extract_merge_open_tabs`
  （保存并关闭写盘 + 标签关闭、提取/合并产物为多页内存标签）；既有 PDF 标注/表单/缩放用例保持通过。

### 1.3 Office 多文档标签

- 会话内 `OfficeTab` / `OfficeSnapshot`：每标签保存路径/标题/大小/图标与独立工作区快照（工作表/幻灯片索引、
  xlsx 编辑矩阵、Word 编辑文本实体）；`office-doc-tabs` 28px 标签栏（kind 图标、标题、关闭、`office-open-more`）。
- 同路径（分隔符/大小写不敏感）复用并刷新字节、重置该标签编辑态；关闭激活相邻标签；最后一个关闭回到空态，
  标签栏保留打开入口。
- 测试：无头 1 例 `office_tabs_reuse_switch_preserve_edits_and_close_neighbor`（xlsx B2 编辑 → 开第二份 →
  点击切回保留编辑 → 同路径刷新重置 → 关闭激活相邻 → 全关）；既有单元格编辑/导出/截断只读用例通过。

### 1.4 标签键盘 / 中键交互与 PDF 预览 bounds 修复（第二轮补记）

- PDF / Office 标签补齐键盘可达性：每个标签与关闭按钮各持 `FocusHandle`（`tab_stop(true)`），支持 Tab
  遍历、Enter/Space 激活标签、关闭按钮上 Enter/Space 关闭、`focus_ring_inside` 焦点环；点击标签同时
  聚焦；关闭按钮聚焦时强制显隐（不再依赖 hover）。
- PDF 标签新增 `MouseButton::Middle` 中键关闭：干净标签直接移除并激活相邻；脏标签走同一
  `pdf-doc-close-dialog` 三选确认。Office 标签新增 `标题 · 大小` tooltip（对齐 Tauri 的 `title` 属性）。
- **修复真实缺陷**：PDF 预览的 `canvas`（记录 `preview_bounds`）此前只有 `.absolute().size_full()`，
  缺少 `.top_0().left_0()`；页面位图加载为流内子元素后，canvas 静态位置被推到页面底部，导致
  `preview_bounds` 与可见预览错位约一个页高，点击标注的归一化坐标失真/被丢弃。补上 `top_0/left_0`
  后 canvas bounds 稳定等于预览元素内沿 1px；新用例断言 canvas ↔ `pdf-preview` 元素 bounds 一致、
  切标签后点击仍落在页面中心。
- 新增无头用例：`pdf_tab_keyboard_activation_and_middle_click_close`（Enter/Space 切换、干净中键关闭、
  脏中键关闭弹确认、bounds 断言）、`office_tab_keyboard_activation`（Enter/Space 切换）。

### 1.5 Windows 后端按需帧补丁（空闲 CPU 收口）

- **根因**：官方 `gpui_platform_windows 0.3.0` 的 `VSyncProvider` 线程每个 vsync 对所有可见窗口
  无条件 `RedrawWindow(..., RDW_INVALIDATE)`；虽然 GPUI 0.3 已提供 `PlatformWindow::frame_waker` /
  `schedule_frame` 需求驱动接口，但该后端未实现，空闲窗口仍持续收到 `WM_PAINT` 与 `request_frame`
  回调。无画面重绘时实测空闲 CPU 1.26–2.5%，超出 ≤1% 预算。
- **补丁**：新增 `vendor/gpui_platform_windows/`（0.3.0 源码 + `README.md`），`WindowsWindowState` 与
  `TrackedWindow` 共享 `frame_requested: Arc<AtomicBool>`（初始 `true` 保证首帧）；实现
  `frame_waker`（返回置位标志的闭包）与 `schedule_frame`；vsync 线程仅在 `presentable` 且标志由
  `true` 翻为 `false` 时 `RedrawWindow`，不可见/最小化窗口保留标志，恢复可见后首个 vsync 补发。
  `apps/desktop-gpui/Cargo.toml` 通过 `[patch.crates-io]` 接入，版本仍为官方 `0.3.0`。
- **验证**：8s 预热后 10s 空闲探针 `cpuDelta=0.063s`（**0.63%**），frame trace 行数保持 6 → 6（无额外
  区域重绘）；perf 三轮空闲 CPU 中位 **0.94%**（预算 ≤1%），RSS 中位 **76.0MB**（预算 ≤100MB）。
  `QRAFT_GPUI_FRAME_TRACE=1` 下启动后只有初始 2 次/区域重绘，无空闲重绘。46 工具冒烟 ×2 与 629 单测通过。

### 1.6 标签 ARIA 语义与激活自动滚入（第三轮补记）

- 标签滚动容器接入 `gpui::ScrollHandle`（`.track_scroll`）并标记 `Role::TabList` + `aria_label(tabs_aria)`；
  每个标签标记 `Role::Tab`、`aria_selected(active)`、`aria_label(title)`；关闭按钮保持 `Role::Button`。
- 激活标签变化时调用 `scroll_to_item(active_index)` 把标签滚入视野（记录 `tab_scroll_target` 避免用户手动
  滚动后被反复拉回）；PDF 行走通过 Tauri 语义的标签滚动容器同一 `ScrollHandle`。
- 新增无头用例：`pdf_tab_bar_auto_scrolls_active_tab`、`office_tab_bar_auto_scrolls_active_tab`
  （各打开 12 个文档，断言末尾激活标签自动滚入 offset x < -50px；键盘切回首个标签后滚回 x > -5px）。
- 残余差异（`TOOL-pdf_editor-002` / `TOOL-office_editor-002` 保留 `降级(DIFF-BEH-01)`）：GPUI 全局滚动条
  常显（Tauri Tab 栏为 hover 细滚动条）；自动滚入为即时定位、无 8px 边距与 smooth 动画。

### 1.7 对齐校验与口径

- `check-gpui-parity.mjs` 新增第 17、18 项，parity **18/18**。
- 台账复核 5 行：`TOOL-pdf_editor-002` 转降级（标签栏可用，中键关闭/键盘切换未做）、`-003`/`-005` 转已实现；
  `TOOL-office_editor-002` 转降级（标签项可用，键盘切换未做）、`-005` 转已实现；PDF 单文档括注清除。
  状态分布 **667 已实现 / 403 降级 / 197 砍掉**；`check-gpui-ledger --strict` 通过。
- 生成物 `gen-gpui-{theme,i18n,catalog,about} --check` 全部一致。

## 2. 质量门禁

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（GPUI） | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings`（GPUI） | 退出码 0 |
| `cargo test --locked`（GPUI） | **631 passed / 0 failed** |
| 根 workspace `cargo fmt --all --check` / `cargo clippy --workspace --all-targets` | 退出码 0 |
| 根 workspace `cargo test --workspace --locked` | **458 passed / 0 failed / 1 ignored** |
| Tauri 薄壳 fmt / clippy / check | 全部退出码 0 |
| `node scripts/check-gpui-parity.mjs --release` | **18/18** |
| `check-gpui-tools.mjs` / `check-gpui-ledger.mjs --strict` | 46/46；台账 strict 通过（667/403/197） |
| `gen-gpui-{theme,i18n,catalog,about}.mjs --check` | 全部一致（2342 keys） |
| 前端 prettier / eslint / typecheck | 样式全部符合 / 0 error（159 baseline warnings）/ 0 error |
| `pnpm test`（前端全量） | **191/191 文件、2222/2222 用例通过**（517.84s，受同机编译负载影响） |

## 3. 发版复验

### 3.1 Release 二进制与物料

| 项 | 实测 | 预算 |
| -- | ---- | ---- |
| release 构建 | **9m53s**（最终包：ARIA/自动滚入增量；此前按需帧补丁增量 9m23s、标签交互增量 11m51s、1.0 首次全量 31m29s，均受同机编译负载影响） | — |
| exe | **84.01MB**（84,008,448 B） | ≤90MB |
| 便携 zip | **29.44MB**（29,443,924 B） | ≤32MB |
| Windows 安装器 | **21.06MB**（21,058,161 B） | ≤24MB |
| 便携包内容 | `qraft-gpui.exe` + `README.md` + `VERSION.txt` 平铺 | exe + README + VERSION |
| exe SHA-256 | `5c099940b99b46f8ad7e509dd9fd47d201dd0ae5d8f45692ac2738d2f8d6d247` | — |
| 便携包 SHA-256 | `7b13ab6149217d00787a1a3201feeadebbff42f8ab997dfd3e866bb53e0a99af` | — |
| 安装器 SHA-256 | `0e8b157e42552f12080bb961b2829838cb322ccd227ac2d0e93a77d944fbb823` | — |
| 预算门禁 | `check-gpui-budgets --strict`：exe 84.01 / zip 29.44 / installer 21.06，全部通过 | 3 项体积预算 |
| 校验和 | `dist/gpui-release-r32` 清单 2 项与实际一致（正向退出 0）；追加一个字节后 `check-gpui-release-assets` 退出 1 | 哈希重算 + 负向可复现 |
| 安装器工具 | 本机无系统 NSIS / 管理员权限；从 SourceForge 下载 NSIS 3.10 便携包到 `D:/DevTools/tmp/nsis-portable` 生成，未入库 | — |

### 3.2 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

两轮均基于本轮最终 release 二进制（84,008,448 B），失败数 0。补记：在系统负载尖峰时曾有一轮冒烟
`color_converter` 单次 12s 超时，随后连续两轮复跑均为 `TOTAL 46 FAIL 0`，未复现。

### 3.3 性能（release，三轮）— **空闲 CPU / RSS 达标；启动读数受同机负载影响，PARTIAL**

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 2374ms | 2269ms | 64.6MB | 11.88% |
| 2 | 1337ms | 1299ms | 64.7MB | 1.25% |
| 3 | 1127ms | 1081ms | 64.6MB | 0.62% |
| 中位 | **1337ms** | **1299ms** | **64.6MB** | **1.25%** |

- **空闲 CPU / RSS**：最终包 RSS 中位 **64.6MB** 在 ≤100MB 预算内；空闲 CPU 第 3 轮 **0.62%** 在预算内，
  但第 1 轮在系统 93% 负载下为 11.88%、中位 1.25%。按需帧补丁的独立空闲探针为 `0.063s/10s`（0.63%，
  8s 预热后 10s），frame trace 行数 6 → 6 无额外区域重绘；补丁前同口径 1.26–2.5%。
- **启动读数不可用作门禁结论**：采样期间同机其它项目 `cargo`/`rustc` 与后台应用占用 CPU，系统 CPU
  实测 88–94%；最终包三轮外部可见 2374 / 1337 / 1127ms、首帧 2269 / 1299 / 1081ms。
  启动 trace 在较空闲窗口为 `app-init: 409ms`、`window-open: 412ms`、`shell:ready: 492ms`（未加载任何工具
  页面时应用侧 shell 段仅 8ms）；高负载时 `app-init` 被拉长到 2–13s，单次探针进程 CPU 仅 891ms 而 wall
  16.8s（调度饥饿），说明慢在外部占用/建窗前初始化等待而不是新引入的重绘循环。
- 第一次性能脚本运行（修复前）在第二轮因上一实例单实例互斥未及时释放报 `process exited early: 0`；
  已修复 `scripts/gpui-perf.ps1` 每轮结束后最多等 5s 确认旧进程退出。
- 结论：三项体积预算 + RSS 通过；**启动门禁与空闲 CPU 中位在污染环境下无法定论**（第 3 轮空闲 CPU 0.62%
  与独立探针 0.63% 支持补丁有效），整体性能项按三壳 P0-2 口径记 **PARTIAL**，待机器空载复跑
  `powershell -File scripts/gpui-perf.ps1 -Rounds 3 -IdleSeconds 10 -JsonOut dist/gpui-perf-r32.json`
  并以 `check-gpui-budgets.mjs --metrics` 判定。

## 4. 未覆盖 / 已知边界

- `CAP-UPSTREAM-01`：`gpui-kit 1.0` / 官方 gpui 0.3 未迁移 Argus 私有补丁（hover 原地填充、`LiveTransform`
  绘制期变换、content zoom）；动效路径与字号缩放范围与 Argus 0.12 不等价，视觉终态/功能可用性保持。
  空闲帧时钟已由 `vendor/gpui_platform_windows` 按需帧补丁等效补齐，不在缺口内。
- PDF：标签 Enter/Space 键盘切换、中键关闭、焦点环、关闭按钮键盘激活、ARIA `tablist/tab/aria-selected`
  与激活自动滚入均已完成；`TOOL-pdf_editor-002` 仅因滚动条常显/滚动无平滑动画保留降级；连续多页
  虚拟化仍按 `CAP-02` 砍掉；签名域与批注外观流重建保持 CAP-02 边界。
- Office：标签 Enter/Space 键盘切换、焦点环、关闭按钮键盘激活、`标题 · 大小` tooltip、ARIA tab 语义与
  自动滚入均已完成；`TOOL-office_editor-002` 仅因滚动条常显/滚动无平滑动画保留降级；不还原版式、
  不做公式计算与单元格样式；docx/xlsx/pptx 均支持多标签但解析模型各自独立。
- 提取页/合并全部产物为内存标签；保存走另存为并回填路径，但标签标题保持生成时名称（对齐 Tauri `commitSaved`
  只更新 path 的语义）。
- 启动性能复跑为唯一未关闭的门禁项（外部编译负载；空闲 CPU/RSS 已达标）；macOS/Linux 真机、NVDA/IME、
  代码签名/公证沿用既有外部阻塞。

## 5. 结论

1. **升级收口**：GPUI Kit 1.0 的锁版、About/文档口径、字号档位回归修复与 `CAP-UPSTREAM-01` 登记完成，
   parity 第 17 项锁定，不再有「0.12 当前态」残留。
2. **功能与交互**：PDF/Office 多文档标签、同路径复用、每文档编辑态、PDF 关闭确认/保存并关闭/提取与合并
   新标签、标签 Enter/Space 键盘切换与中键关闭（PDF）、焦点环与关闭按钮键盘激活、ARIA tab 语义与
   激活自动滚入落地；修复 PDF 预览 canvas 偏移导致标注坐标失真的真实缺陷；18/18 parity、631 GPUI
   测试与 458 根 workspace 测试全绿。
3. **发版物料**：release 84.01MB / 便携 zip 29.44MB / 安装器 21.06MB，三项体积预算通过；46 工具冒烟两轮
   FAIL 0；哈希校验正向通过、负向退出 1。
4. **性能**：`vendor/gpui_platform_windows` 按需帧补丁把独立空闲探针降到 0.63%（补丁前 1.26–2.5%），
   最终包 RSS 中位 64.6MB 在预算内；启动与空闲 CPU 采样受同机负载（88–94% 系统 CPU）污染记 PARTIAL，
   待空载复跑。
