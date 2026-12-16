# Rune 收官对齐计划（第 37 轮起）：功能共享真源、Argus 工艺与包体收口

> 2026-12-15 · 基线 `main` @ `b4ca00d`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md` / `01-acceptance.md`：布局、工具目录与功能以 Qraft
> GPUI / Tauri 为真相源；组件工艺、交互细节与运行时性能以 Argus 为质量基准；
> 目标是把 Rune 从「覆盖对齐、深度落后」推进到与 GPUI/Tauri 同档的可发布状态。

## 0. 总路线（原子节点）

每个节点都可独立提交、独立验证；阶段完成后回到 `main` 保持可运行、门禁全绿。

### 阶段 A：基线与口径（本轮）

| 节点 | 交付物 | 验收条件 | 预估 |
| ---- | ------ | -------- | ---- |
| A1 基线复跑 | 记录 `check.sh` 与 `check-rune-parity --release` 现状 | `check.sh` 450 passed / 2 ignored；parity 23/23 | 20m |
| A2 全面差距审计 | 功能（对照 GPUI/Tauri 源码）、Argus 工艺、包体三类只读审计 | 每条差距有 file:line 证据；文档过期项单列 | 60m |
| A3 路线与轮计划 | 本文件 + `30-round37-verification.md` 模板 | 节点有交付标准/验收/预估 | 20m |

### 阶段 B：功能深度对齐（对照 GPUI/Tauri 源码）

| 节点 | 交付物 | 验收条件 | 预估 |
| ---- | ------ | -------- | ---- |
| B1 PDF 表单/标注改用共享真源 | Rune 以 `#[path]` 复用 `apps/desktop-gpui/src/logic/{pdf_form,pdf_overlay,pdf_edit}.rs`，删除自研 `logic/pdf_edit.rs`（940 行）；表单面板/标注面板/工具条/状态按共享 API 适配 | 签名域与按钮域只读识别；`/Ff` 继承与 fully-qualified 域名；只写变更域；逐域错误；页面范围提取；标注/表单/提取/合并往返测试；`cargo test` 全绿 | 4h |
| B2 工作表截断禁编辑 | `begin_sheet_cell_edit` 对 `truncated` 表拒绝编辑并提示（GPUI `editable = !truncated` 同口径） | 单测：截断表点击不进入编辑；UI 不挂内联输入框 | 30m |
| B3 文档口径校正 | 更新 `docs/three-shell-comparison.md`、`docs/three-shell-delivery-status.md`、`README.md`、`prd/rune-migration/01-acceptance.md` 中已过期的 Rune 描述（内联 HTML、自定义强调色、popout 80ms、200 行上限、zip 尺寸、docx 表格、单文档） | 每条描述有代码/实测证据；不再出现与 HEAD 矛盾的结论 | 1h |
| B4 编辑器能力补齐（独立评估） | 逐项验证 rune-kit 是否具备绘制钩子；可落地项（如查找替换增强、缩进参考线替代）落地，不可落地项书面保留 | 有测量/上游证据；不回退既有 450+ 测试 | 后续轮 |

### 阶段 C：Argus 交互工艺对齐

| 节点 | 交付物 | 验收条件 | 预估 |
| ---- | ------ | -------- | ---- |
| C1 审计与差距表 | Argus `src-gpui` 组件/动效/菜单/提示/对话框/列表约定 vs Rune 实现 | 差距表含 Argus 证据与 Rune 现状（或已对齐判定） | 审计内完成 |
| C2 浮层模态语义 | 所有浮层根接 `.modal(...)` / `.modal_trap()`、`role("dialog")` + label；打开时聚焦首个控件，关闭自动归还焦点 | `open_overlay` 路径统一聚焦；Esc/外部点击关闭最上层；无头断言焦点归还 | 2h |
| C3 动效时序对齐 Argus | 浮层缩放 250ms settle / 淡入 83ms / 淡出 100ms；遮罩线性 167ms；`editor_close` / `tree_dialog` / `update_modal` 补 presence 转场；更新日志折叠动效 | 每个 `transition_*` 参数与 `motion.rs:15-24` 同值；无头渲染不 panic | 1.5h |
| C4 按钮/行控件统一 | 抽出 `ui` 动作行 helper（role/label/focusable/press_on_return/hover/press/help/disabled）；迁移审计列出的裸 `on_press` 行与三个手写模态按钮 | 审计清单中鼠标专属控件清零；Enter 可触发 | 2h |
| C5 悬停/按压节拍全局化 | `Kit.motion` 或根级 `.hover_motion`（167ms 减速 / 100ms 按压）覆盖 `.hover()` 站点 | 47 处 hover 站点统一曲线；无头 hover 帧差可测 | 1h |
| C6 Tooltip 覆盖与截断提示 | 所有纯图标控件补 `.help()`；截断文本加 `.help_when_truncated()`；文案入双语 | 图标控件 0 处无 help；截断提示有单测 | 1.5h |
| C7 Rune 内建文案本地化 | 启动与切换语言调用 `rune::set_labels`/`set_locale`（剪切/复制/粘贴/全选/最小化/最大化/还原/关闭等）；替换硬编码 close | 中英切换后内建菜单/标题栏名称正确；生成物/单测覆盖 | 1h |
| C8 选择态统一 | palette / search 功能命中改实色 accent + accent-foreground（与 GPUI/Argus 一致）；文本命中一致 | 无头渲染选择态颜色断言 | 45m |
| C9 键盘语义补齐 | 侧栏搜索 Esc 清空 / Down 进入列表；模态 Enter 主操作；历史/搜索 Home/End/PageUp/PageDown；侧栏 roving 箭头 | 每项 headless 断言；与 GPUI 行为一致 | 2h |
| C10 Toast 生命周期 | 最多 4 条、溢出与悬停离开走 167ms 退出（`leaving` + `tx.animated()`）；可选动作/关闭 | toast 退出动画有 headless 证据；悬停暂停保持 | 1.5h |
| C11 右键菜单危险/说明项 | 树删除、标签关闭类菜单项 `.danger(true)`；按需 `.description`/`.badge` | 菜单项属性断言 | 30m |
| C12（可选）拖拽反馈 / 更新日志可键盘展开 / 浮层可拖动 | 逐项评估 rune-kit 能力后落地 | 有 headless 断言或上游证据 | 后续轮 |

### 阶段 D：性能与包体（P3-1 / P3-2）

| 节点 | 交付物 | 验收条件 | 预估 |
| ---- | ------ | -------- | ---- |
| D1 包体收口 | NSIS `SetCompressorDictSize` 调优；便携 zip 改 7-Zip Deflate `-mx=9`（保留标准 zip 兼容性）；裁剪 rune 默认特性（先评估 `embedded-fonts` 等） | 便携 zip ≤28MB、安装器 ≤20MB 或记录未达与瓶颈；exe/zip/installer 三件套实测；安装/卸载冒烟 | 2–3h |
| D2 启动与空闲读数 | 空载下用 `scripts/three-shell-perf.ps1` / `gpui-argus-perf.ps1` 复测首帧、外部可见、RSS、空闲 CPU | 每项三轮中位数写回 `docs/performance-baseline.md`；Rune 首帧 ≤300ms 或记录瓶颈 | 1h |
| D3 执行路径基准 | 复用 `crates/qraft-core/benches/tool_execute.rs` 记录小输入/1MB 端到端 | 读数与 GPUI 同档（≤0.2ms 小输入） | 30m |

### 阶段 E：发版流程与常态化对标

| 节点 | 交付物 | 验收条件 | 预估 |
| ---- | ------ | -------- | ---- |
| E1 发版全链路 | `release.mjs --check`、便携包、NSIS 安装器、安装/卸载冒烟、46 工具 smoke ×2 | 全部退出码 0；资产命名/版本/SBOM/SHA256 一致 | 1–2h |
| E2 对标校验机制 | `check-rune-parity.mjs --release --write`、`three-shell-parity-report.mjs`、每周 workflow 复核；报告事实与代码同步 | parity 23/23（或新增项）；报告无过期结论 | 30m |
| E3 文档与账本 | README/PORTABLE-README/CHANGELOG 边界、验收文档、`.goal-loop-ledger.md` | 文档与实测一致；提交信息规范 | 45m |

### 阶段 F：最终交付门禁

| 节点 | 交付物 | 验收条件 | 预估 |
| ---- | ------ | -------- | ---- |
| F1 Rune 门禁 | `bash apps/desktop-rune/scripts/check.sh` ×2 | fmt/clippy/test 全绿，测试数 ≥450 且新增项通过 | 30m |
| F2 三壳门禁 | GPUI fmt/clippy/test；根 workspace fmt/clippy/test；Tauri 薄壳 fmt/clippy/check；前端 prettier/lint/typecheck/vitest | 全部退出码 0 | 1–2h |
| F3 发布验收 | release 构建、便携/安装器、安装/卸载、46 工具 smoke、性能读数 | 证据入 `30-round37-verification.md` 与账本；工作树干净 | 1h |

## 1. 本轮（第 37 轮）范围

本轮执行 A1–A3、B1–B3、D1，并把结果写入 `30-round37-verification.md` 与账本。
C 阶段按 Argus 工艺审计结果在后续轮次逐项推进；B4/D2/E/F 在后续轮次收口。

## 2. 差距判定（第 37 轮审计）

### 2.1 功能（对照 GPUI 源码）

| 能力 | GPUI / Tauri | Rune（本轮前） | 证据 |
| ---- | ------------ | -------------- | ---- |
| PDF 表单域类型 | `pdf_form.rs`：Text / Checkbox / Radio / Dropdown / OptionList / Button / Signature | `pdf_edit.rs`：Text / Checkbox / Radio / Choice；无 Signature/Button；`Ch` 不分下拉/列表 | `apps/desktop-gpui/src/logic/pdf_form.rs:16-31,300-320`；`apps/desktop-rune/src/logic/pdf_edit.rs:17-22,517-524` |
| PDF 单选框标志位 | `1<<15` Radio、`1<<16` Pushbutton、`1<<17` Combo | 误用 `1<<16` 当 Radio、`1<<6` 当 Pushbutton → 真单选组显示成复选、按钮显示成单选 | `pdf_form.rs:303-320`；`pdf_edit.rs:520-522,635-637` |
| PDF 签名域 | 识别为 `Signature`，`read_only=true`，不写回 | 完全不识别（`FT=Sig` 被丢弃） | `pdf_form.rs:148-150,292,317` |
| PDF 只读域 | 只读行仅展示值；Checkbox/Radio/Select 不渲染 | 仅文本域 `.read_only`，其余仍可点 | `pdf_editor.rs:2014-2027`；`documents.rs:406` |
| PDF 写回 | 只提交相对初始值变化的域；逐域错误 `FormOutcome{bytes,errors}` | 全量提交；无只读守卫；单域失败整体中止 | `pdf_editor.rs:608-622`；`pdf_edit.rs:262-311` |
| PDF 域名/标签 | 父域 `/T` 以 `.` 连接，短标签冲突回退全名；继承 `/FT` 与 `/Ff` | 仅本地 `/T`；只继承 `/FT` | `pdf_form.rs:226-242`；`pdf_edit.rs:504-516` |
| PDF 页面范围提取 | `parse_page_range` + 工具栏范围输入 + 提取 | 仅「提取本页」 | `logic/pdf_edit.rs:177`；`ui/tools/pdf_editor.rs:833-925`；`ui/documents.rs:136-149` |
| 工作表截断 | 截断表只读（`editable = !truncated`） | 截断表仍可进入单元格编辑 | `ui/tools/office_editor.rs:797-805`；`tools/documents.rs:1233-1257` |
| Markdown 内联 HTML | 白名单转换 | **已对齐**（`inline_html_to_markdown` 已接线） | `logic/html.rs:11-32`；`ui/documents.rs:1882` |
| 自定义强调色 | 支持 | **已对齐**（`custom_accent` + 7 主题） | `theme.rs:452`；`ui/settings.rs:312-370` |
| popout 同步 | 共享实体/回写 | **已对齐**（`SYNC_SLOT` 80ms） | `app.rs:108,116,927-965` |
| docx 表格结构化编辑 | 无（段落级，表格单元格文本随段落扁平化） | 与 GPUI 同（共享 `office_edit.rs`）；无 Rune 独有差距 | `logic.rs:52-53`；`logic/office_edit.rs:4-5` |
| 不还原 Office 版式 / Markdown WYSIWYG / 编辑器 LSP·Minimap·吸顶 | 无（GPUI 同） | 已书面登记为非目标/上游阻塞 | `01-acceptance.md`；`54` |
| PDF 多文档标签 | 无（两壳均单文档） | 无 | `three-shell-delivery-status.md:30` |

### 2.2 包体（D1）

| 资产 | 现状 | 目标 | 可用杠杆 |
| ---- | ---- | ---- | -------- |
| release exe | 79,675,904 B | 间接（zip/installer 由它压缩） | 裁剪 `rune` 默认特性（`embedded-fonts` 等）；评估 `lto="fat"`；`opt-level` 受首帧约束 |
| 便携 zip | 31,665,942 B（30.2 MiB） | ≤28 MB | 7-Zip Deflate `-mx=9` 实测 30,519,689 B（−1.1MB）；需叠加 exe 体积下降 |
| NSIS 安装器 | 23,090,402 B（22.0 MiB） | ≤20 MB | `SetCompressorDictSize`（默认 8MB，可试 64/128）；exe 体积下降 |

### 2.3 Argus 工艺

由只读审计（Argus `src-gpui` ↔ Rune `src/ui`）给出，结论并入阶段 C 的逐项清单；
本轮不修改工艺代码，避免与 B/D 阶段混批提交。

## 3. 设计约束

- 功能逻辑单一真源：Rune 不复制 GPUI 的 PDF 纯逻辑，统一 `#[path]` 复用
  `apps/desktop-gpui/src/logic/{pdf_form,pdf_overlay,pdf_edit}.rs`（与 `json_repair` 同法）。
  共享模块只依赖 `std` / `lopdf` / `crate::logic::pdf`，Rune 已复用同一 `pdf.rs`。
- 删除 Rune 自研 `logic/pdf_edit.rs` 前确认全部调用点迁完、测试补齐；不保留双实现。
- 文件对话框与写盘流程沿用 Rune 既有 `write_pdf` / `tx.save_file`，不改写已发布数据格式。
- 包体优化不牺牲功能与首帧：任何 `opt-level` / 特性裁剪须有 release 实测（启动、RSS、
  46 工具 smoke）对照；`panic = "unwind"` 保持不变（`catch_unwind` 依赖）。
- 共享逻辑改动必须同时过 GPUI 与 Rune 测试；Rune 侧改动不改 GPUI 行为。
- 仍保留边界：Office 版式还原、Markdown WYSIWYG、编辑器 LSP/Minimap/吸顶、PDF 多文档
  标签、macOS/Linux 发布、Authenticode、NVDA 真机；不做无证据的"全面对齐"声明。

## 4. 验证命令

```bash
cd apps/desktop-rune && bash scripts/check.sh
node scripts/check-rune-parity.mjs --release --write
cd apps/desktop-rune && node scripts/release.mjs --check
cd apps/desktop-rune && cargo build --release --locked
cd apps/desktop-rune && node scripts/package.mjs
cd apps/desktop-rune && powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-installer.ps1
cd apps/desktop-rune && node scripts/verify-portable.mjs
```
