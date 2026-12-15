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

### 1.4 对齐校验与口径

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
| `cargo test --locked`（GPUI） | **627 passed / 0 failed** |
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
| release 构建 | **31m29s**（`gpui-kit 1.0` / 官方 gpui 0.3.0 首次 release 编译 + 同机其它项目 rustc 负载） | — |
| exe | **83.94MB**（83,939,840 B） | ≤90MB |
| 便携 zip | **29.42MB**（29,423,462 B） | ≤32MB |
| Windows 安装器 | **21.05MB**（21,052,384 B） | ≤24MB |
| 便携包内容 | `qraft-gpui.exe` + `README.md` + `VERSION.txt` 平铺 | exe + README + VERSION |
| exe SHA-256 | `3ce4b170a26dda18728306e9231363c792fa2eeaae23a63592a34165d47e664c` | — |
| 便携包 SHA-256 | `2f0c0996f0fef83e01486931573c88d6081bcbf2615799ee8e6b8af45a0b3a16` | — |
| 安装器 SHA-256 | `7f8cd540c7577c025e6d0c09c7530a100c94ee772c0a1e7da982b8828799bd37` | — |
| 预算门禁 | `check-gpui-budgets --strict`：exe 83.94 / zip 29.42 / installer 21.05，全部通过 | 3 项体积预算 |
| 校验和 | `dist/gpui-release-r32` 清单 2 项与实际一致（正向退出 0）；追加一个字节后 `check-gpui-release-assets` 退出 1 | 哈希重算 + 负向可复现 |
| 安装器工具 | 本机无系统 NSIS / 管理员权限；从 SourceForge 下载 NSIS 3.10 便携包到 `D:/DevTools/tmp/nsis-portable` 生成，未入库 | — |

### 3.2 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

两轮均基于本轮最终 release 二进制（83,939,840 B），失败数 0。

### 3.3 性能（release，三轮）— **受同机编译负载污染，PARTIAL**

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 3753ms | 2888ms | 63.6MB | 1.56% |
| 2 | 3717ms | 3174ms | 63.7MB | 3.75% |
| 3 | 2900ms | 2601ms | 63.5MB | 2.19% |
| 中位 | **3717ms** | **2888ms** | **63.6MB** | **2.19%** |

- 第一次运行（修复脚本前）在第二轮因上一实例单实例互斥未及时释放而 `process exited early: 0`；
  已修复 `scripts/gpui-perf.ps1`：每轮强制结束进程后等待最多 5s 确认完全退出再启动（与冒烟脚本同口径）。
- 该组读数**不可用于通过或否定性能门禁**：采样时同机存在其它项目的 `cargo`/`rustc` 编译进程（`omnipass` 的
  `cargo build --release --bin omnipass-gpui`、`cargo test --test pure_logic` 与 `orbit` 的 desktop-gpui 构建），
  实测 7–17 个 rustc/cargo 占用 CPU。第三轮启动 trace：`app-init: 2234 ms`（空载基线约 204ms，慢约 10 倍）、
  `window-open: 2242 ms`，而本应用 `shell:ready` 仅 2600ms（进入 shell 后各阶段 1–3ms）。
- RSS 63.6MB 在 ≤100MB 预算内；启动与空闲 CPU 读数受外部负载放大，按三壳 P0-2 口径记 **PARTIAL**，需在机器
  空载时复跑 `powershell -File scripts/gpui-perf.ps1 -Rounds 3 -IdleSeconds 10 -JsonOut dist/gpui-perf-r32.json`
  并以预算脚本判定。
- 收尾前在仍有 4 个外部 rustc/cargo 时复跑一次：第 2 轮 external=2243ms / RSS 75.1MB / idleCpu=2.66%，
  第 3 轮启动 20s 内未取得主窗口句柄（同机编译占用），脚本按预期报 `no main window` 退出 1；进一步证实
  该组读数不可作为产品性能回归依据，仍按 **PARTIAL** 留待空载复跑。

## 4. 未覆盖 / 已知边界

- `CAP-UPSTREAM-01`：`gpui-kit 1.0` / 官方 gpui 0.3 未迁移 Argus 私有补丁（hover 原地填充、`LiveTransform`
  绘制期变换、content zoom）；动效路径与字号缩放范围与 Argus 0.12 不等价，视觉终态/功能可用性保持。
- PDF：标签中键关闭与 Enter/Space 键盘切换未做（GPUI 无中键点击绑定 / 标签未接焦点环），台账
  `TOOL-pdf_editor-002` 记降级；连续多页虚拟化仍按 `CAP-02` 砍掉；签名域与批注外观流重建保持 CAP-02 边界。
- Office：标签项未接 Enter/Space 键盘切换与 `标题 · 大小` 原生 title（`TOOL-office_editor-002` 记降级）；
  不还原版式、不做公式计算与单元格样式；docx/xlsx/pptx 均支持多标签但解析模型各自独立。
- 提取页/合并全部产物为内存标签；保存走另存为并回填路径，但标签标题保持生成时名称（对齐 Tauri `commitSaved`
  只更新 path 的语义）。
- 性能复跑为唯一未关闭的门禁项（外部编译负载）；macOS/Linux 真机、NVDA/IME、代码签名/公证沿用既有外部阻塞。

## 5. 结论

1. **升级收口**：GPUI Kit 1.0 的锁版、About/文档口径、字号档位回归修复与 `CAP-UPSTREAM-01` 登记完成，
   parity 第 17 项锁定，不再有「0.12 当前态」残留。
2. **功能**：PDF/Office 多文档标签、同路径复用、每文档编辑态、PDF 关闭确认/保存并关闭/提取与合并新标签落地，
   18/18 parity、627 GPUI 测试与 458 根 workspace 测试全绿。
3. **发版物料**：release 83.94MB / 便携 zip 29.42MB / 安装器 21.05MB，三项体积预算通过；46 工具冒烟两轮
   FAIL 0；哈希校验正向通过、负向退出 1。
4. **性能**：RSS 63.6MB 在预算内；启动/空闲 CPU 读数受同机其它项目 rustc/cargo 污染记 PARTIAL，待空载复跑；
   应用壳自身 trace（shell:ready 前后 1–3ms）未见新引入的常驻开销。
