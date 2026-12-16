# Rune 第三十七轮验收：PDF 共享真源、Argus 工艺审计与包体收口

> 2026-12-16 · `desktop-rune` 0.3.8 · 基线 `main` @ `92057f1`
> 计划：`29-round37-plan.md` · 快照 commit `82bf8554…` / lock `68077cb1…`

## 1. 结论

| 项 | 结果 |
| --- | --- |
| PDF 表单/标注共享真源 | 通过：Rune 以 `#[path]` 复用 GPUI `pdf_form.rs` / `pdf_overlay.rs` / `pdf_edit.rs`，删除自研 940 行 `logic/pdf_edit.rs`；签名/按钮域只读、单选/按钮标志位修正、`/Ff` 继承、只写变更域、逐域错误、页码范围提取 |
| 工作表截断只读 | 通过：`begin_sheet_cell_edit` 拒绝截断表并提示；UI 不再给截断表挂可点击单元格（对齐 GPUI `editable = !truncated`） |
| Argus 工艺审计 | 完成：10 项可落地差距 + 12 项已对齐判定入计划 C2–C12（本轮不改工艺代码，避免混批） |
| 包体收口 | 部分达成：exe 79,675,904 → **78,543,360 B**；便携 zip 31,665,942 → **30,017,760 B（28.63 MiB）**；NSIS 安装器 23,090,402 → **22,020,405 B（21.0 MiB）**；距 zip ≤28MB / installer ≤20MB 还差 0.63 / 1.0 MiB（下一步见 §5） |
| 对标文档刷新 | 完成：三壳对比报告 Rune 列按代码事实校正（U2 8→9、U3 6→7、F3 7→8；总分 7.18→7.35；UI 6.50→6.83、F 7.50→7.67），交付状态表 P1-4/P2-3 更新 |
| 测试 | `check.sh` ×2：**465 passed / 0 failed / 2 ignored**（450 → +13 共享 PDF 单测 +2 Rune 集成用例） |
| 46 工具冒烟 | `every_tool_opens_and_renders` ×2：**1 passed / 0 failed**（各 466 filtered） |
| 对齐度 | `check-rune-parity --release` ×2：**23/23 通过**；`check-gpui-parity`：**16/16** |
| 安装器 | 静默安装/卸载冒烟通过（目录、ProgID、`Applications\qraft-rune.exe`、开始菜单、卸载项全部清除） |

## 2. PDF 共享真源（B1）

### 2.1 改动

- `src/logic.rs`：新增 `#[path]` 引入 `apps/desktop-gpui/src/logic/pdf_form.rs`、
  `pdf_overlay.rs`、`pdf_edit.rs`；删除 `src/logic/pdf_edit.rs`（940 行）。
- `src/tools/mod.rs`：`pdf_form_fields` 改用 `pdf_form::FormField`；
  `pdf_overlays` 改用 `pdf_overlay::OverlayItem`（`id`/1-based `page`/相对页宽字号/可选颜色）；
  新增 `pdf_overlay_seq`（稳定标注 id）与 `pdf_range: TextEdit`（页码范围输入）。
- `src/tools/documents.rs`：
  - 载入：页面尺寸改取 `PdfDoc::page_sizes`；表单域用 `pdf_form::extract_fields`；
    初始值用 `initial_values`（复选 `true`/`false`，按钮/签名域不入表）；文本编辑模型只建
    `FieldKind::Text`。
  - 保存：只提交相对初始值变化的域（`changed`），`apply_values` 返回 `FormOutcome{bytes,errors}`；
    按新字节 `refresh_form_state` 重建面板；逐域错误写入 `pdf_edit_status`。
  - 标注：`add_pdf_overlay` 创建 `OverlayItem`（字号按 `14pt / 页宽` 归一化，颜色取类型默认色，
    1-based 页号）；`write_pdf_overlays` 用 `apply_overlays` 并报告 `errors`。
  - 提取：新增 `extract_pdf_pages`（`parse_page_range` + `extract_pages`，文件名 `<stem>-pages.pdf`）。
- `src/ui/documents.rs`：
  - 工具条新增页码范围输入（`pdf-range-input`，提示 `1-3,5,8-`，留空为全部页）与「按范围提取」按钮。
  - 表单面板：域名显示 `field.label`；只读域只展示值（空值显示「只读」）；`Button`/`Signature`
    显示 `—`；复选读取 `pdf_form_values` 实时值；`Radio`/`Dropdown`/`OptionList` 用选项 chip
    并读取实时选中值；保存按钮仅在 `pdf_form::has_changed` 为真时出现。
  - 标注面板/预览：按新 `OverlayItem` 字段读取（1-based 页过滤、`font_size.unwrap_or(0.02) × 预览宽`、
    `width/height.unwrap_or(默认)`、颜色 `color.or(kind.default_color())`）。
- `src/app.rs`：`pdf-mark` 场景 `OverlayKind` 路径改为 `pdf_overlay`。

### 2.2 对齐收益（对照 GPUI 同一实现）

| 能力 | 第 37 轮前（Rune 自研） | 第 37 轮后（共享真源） |
| --- | --- | --- |
| 域类型 | Text/Checkbox/Radio/Choice | Text/Checkbox/Radio/Dropdown/OptionList/Button/Signature |
| 标志位 | `1<<16` 当 Radio、`1<<6` 当 Pushbutton（错） | `1<<15` Radio、`1<<16` Pushbutton、`1<<17` Combo（与规范一致） |
| 签名域 | 不识别 | `FieldKind::Signature`，`read_only=true`，不写回 |
| 域名/标签 | 仅本地 `/T`，无标签；只继承 `/FT` | 父域 `/T` 以 `.` 连接；短标签冲突回退全名；继承 `/FT` 与 `/Ff` |
| 写回 | 全量提交、单域失败整体中止 | 只提交变更域、逐域错误、不触碰未修改域 |
| 只读域 | 仅文本域只读，其余仍可点 | 只读行只展示值，不渲染控件 |
| 页面提取 | 仅当前页 | 页码范围解析（`1-3,5,8-`，开放区间、越界校验） |

### 2.3 测试与验证

- 共享模块 13 个单测随 Rune 运行（`pdf_form` 6、`pdf_overlay` 4、`pdf_edit` 3）。
- 新增 Rune 集成用例：
  - `tools::documents::tests::pdf_form_state_uses_shared_model_and_signature_is_read_only`：
    `AcroForm` 三域（Text/Checkbox/Sig）→ `refresh_form_state` 后签名域只读且不入初始值、
    复选初始值 `true`、编辑模型只含文本域、`has_changed` 为假、空提交字节不变、范围解析正负例。
  - `tools::documents::tests::truncated_sheet_rejects_cell_edit`：截断表点击不进入编辑且状态提示；
    非截断表可编辑。
- `cargo clippy --all-targets -- -D warnings` 0；`check.sh` ×2 465 passed。

## 3. 工作表截断只读（B2）

- `begin_sheet_cell_edit` 读取当前工作表 `truncated`，为真时清 `cell_edit` 并写状态
  「工作表超过解析上限，仅可查看，不能编辑 / Sheet exceeds the parsed limit; it is read-only」。
- `sheet_body` 对截断表不再给单元格挂 `cursor(Pointer)` 与 `on_press`（`editable = !sheet.truncated`）。
- 与 GPUI `office_editor.rs:797-805` 的 `editable = !sheet.truncated` 同口径；未截断表编辑/导出不变。

## 4. Argus 交互工艺审计（C 阶段输入）

只读审计对照 Argus `src-gpui` 与 Rune `src/ui`，确认「已对齐、不重做」的项目：

- 焦点环（2px/3px 偏移，`cx.focus_ring`）、悬浮提示外观（12px/420px/无阴影/焦点显示）、
  rune-kit 菜单键盘导航与快捷键列、滚动条 Qraft CSS 口径（10px/6px/28px）、标题栏 32px、
  浮层缩放/透明度 presence 基础、搜索/面板列表 Up/Down/Home/End/PageUp/PageDown/Enter、
  空态/加载态居中、减少动效、页面 250ms 转场、欢迎页工具卡 hover（光晕/2px 上移/图标 1.05）、
  侧栏搜索清除按钮、Toast 4s + 悬停暂停。
- 主要缺口（已写入计划 C2–C11）：
  1. 浮层不是真正模态（无 focus trap/inert/初始焦点/焦点归还/dialog role）；
  2. 浮层/遮罩动效时序与 Argus 规格不一致（缩放 250ms settle、淡入 83ms、淡出 100ms、遮罩线性 167ms；
     三个手写模态无转场）；
  3. 动作控件缺一致 hover/press/Enter 激活与 help（审计列出裸 `on_press` 行、三个手写模态按钮等）；
  4. hover/press 节拍未全局应用（`Kit.motion` 未配置，47 处 `.hover()` 直接切换）；
  5. Tooltip 覆盖稀疏（仅 10 处 `.help()`；41 处 `.truncate()` 无截断提示）；
  6. Rune 内建文案未本地化（未调用 `rune::set_labels`/`set_locale`）；
  7. 选择态不一致（search 功能命中用 10% 主色、文本命中用实色 accent）；
  8. 键盘语义缺口（侧栏搜索 Esc 清空/Down 进列表、模态 Enter 主操作、历史列表 Home/End/PageUp/PageDown、
     侧栏 roving 箭头）；
  9. Toast 溢出/悬停离开直接移除（无 `leaving` 过渡），无动作/关闭；
  10. 右键菜单未用 `.danger(true)` 标记破坏性项。

下一轮按 C2→C11 顺序每项一个提交（先模态语义与动效时序，再控件/键盘/本地化）。

## 5. 包体收口（D1）

### 5.1 读数（2026-12-16 构建）

| 资产 | 第 36 轮 | 第 37 轮 | 变化 | 目标 |
| --- | ---: | ---: | ---: | ---: |
| release exe | 79,675,904 B（75.98 MiB） | **78,543,360 B（74.90 MiB）** | −1.08 MiB | 间接 |
| 便携 zip | 31,665,942 B（30.20 MiB） | **30,017,760 B（28.63 MiB）** | −1.57 MiB | ≤28 MB（29,360,128 B） |
| NSIS 安装器 | 23,090,402 B（22.02 MiB） | **22,020,405 B（21.0 MiB）** | −1.02 MiB | ≤20 MB（20,971,520 B） |

- 便携 zip SHA-256：`df2632e9e1e78cb0f087f28f979737fb39c2d76d1507a57a988fb8f7d65651eb`
  （`verify-portable.mjs` 4/4 + SBOM 734 组件通过）。
- 安装器 SHA-256：`c316009cd482dd8bfed7beb697dac601f5dbd53a826703eaeb1997ee4360d697`
  （VIProductVersion 0.3.8；安装/卸载冒烟见 §1）。
- 采样环境负载较高（其他项目并发编译，CPU 负载 100%），zip/安装器压缩只与二进制内容相关，读数有效。

### 5.2 措施

1. **裁剪 rune 默认特性 `embedded-fonts`**（−1.13 MB exe）：`Cargo.toml` 以 `default-features = false`
   逐项保留其余默认特性（accessibility/dbus/hunspell/jspi/macos-media/metal-backend/png/svg/
   wayland-*/web-video/x11 + tooling）。本壳启动注入系统字体栈
   （Segoe UI Variable Text / Segoe UI / Microsoft YaHei UI；Cascadia Code / Consolas），不依赖内嵌 Inter。
   验证：debug `--snap --scene welcome` 仍为 **608 布局节点 / 1125 字形**（与内置字体时一致）；
   release 安装版 `--snap --scene welcome` 也产出 368 KB 截图。`cargo check` debug + release 均通过。
2. **便携 zip 改用 7-Zip Deflate `-mx=9`**（`package.mjs` 优先定位 `7z`，缺失回退 `Compress-Archive`/`tar`；
   实测 30,017,760 B；旧 Compress-Archive 约 31.4 MB 档）。
3. **NSIS `SetCompressorDictSize 64`**（默认 8 MB LZMA 字典）：安装器 22.02 → 21.0 MiB；
   128 MB 触发 32 位 makensis `deflateInit` 失败（−2），故取 64。脚本注释保持 ASCII（中文注释会让
   makensis 报 bad text encoding）。
4. `installer.nsi` 的 `check-rune-installer.mjs` 仍 OK（扩展名 40 / ProgID Qraft.Rune / exe qraft-rune.exe）。

### 5.3 未达目标与下一步（下一轮 D1 续）

- 距 zip ≤28 MB 差 657,632 B（0.63 MiB）；距 installer ≤20 MB 差 1,048,885 B（1.0 MiB）。
- 候选杠杆（按风险从低到高）：
  - 将 rune `tooling`（headless `--snap/--scene/--tree`，约 3.5 MB exe）改为可选特性：
    `cargo test`/开发构建默认带，发布构建用 `--no-default-features`（同步 `release.mjs`、
    `rune-compile.yml`、`04-release-process.md`、README 的发布命令）；预计 zip/installer 均可进预算。
  - `lto = "fat"` / `opt-level = 2` 实验（需对照首帧与工具执行；GPUI 同类实验显示 opt-level=s 会拖慢首帧，
    不换启动）。
  - 其他：检查 `windows` crate 特性裁剪、`rune-kit` 资产体积。

## 6. 性能读数（受污染，仅趋势）

`powershell -File scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/three-shell-perf-rune-r37.json`
（采样时同机 8 个 cargo/rustc 进程、CPU 负载 100%，**不作为定稿**）：

| 轮 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct |
| --- | ---: | ---: | ---: | ---: |
| 1 | 3030 | 493.2 | 85.41 | 0 |
| 2 | 242 | 1176.9 | 84.71 | 0 |
| 3 | 165 | 595.0 | 85.02 | 0.16 |
| 中位 | 242 | 595 | 85.02 | 0 |

- RSS 与第 30 轮（83.1–84.3 MB）同档；空闲 CPU 0%；首帧/外部可见受并发编译明显拉高，**空载复测待 D2**。
- 第 36 轮 release 基线（相同脚本口径，未含本轮裁剪）需在空载时一起复测，再决定是否更新
  `docs/performance-baseline.md` 与交付状态表的 P3-1/P3-2。

## 7. 门禁与提交

```text
bash apps/desktop-rune/scripts/check.sh                          ×2  fmt/clippy 0，465 passed / 2 ignored
cargo test every_tool_opens_and_renders                          ×2  1 passed / 0 failed
node scripts/check-rune-parity.mjs --release --write             23/23（tools 46/46 · shortcuts 42/42 · todo 0）
node scripts/check-gpui-parity.mjs                               16/16
node apps/desktop-rune/scripts/check-rune-installer.mjs          OK（40 扩展名）
node scripts/three-shell-parity-report.mjs --check               通过（46/46/46）
node apps/desktop-rune/scripts/release.mjs --check               静态接线通过
node apps/desktop-rune/scripts/verify-portable.mjs               verified: ok（4/4 + SBOM 734）
powershell -File apps/desktop-rune/scripts/package-installer.ps1 OK（21.0 MB）
```

提交：

- `761126f` docs(rune): 落盘收官对齐计划与 Argus 工艺差距清单
- `3c0c2fa` feat(rune): PDF 表单/标注改用 GPUI 共享真源，补签名域与页码范围提取
- `6897703` perf(rune): 裁掉内嵌 Inter 回退字体并调优 zip/NSIS 压缩
- `92057f1` docs: 按第 37 轮事实刷新三壳对标报告与交付状态
- 本验收文档 + `parity-report.md` 刷新 + 账本（同批提交）

## 8. 仍保留 / 下一轮

- C2–C11：Argus 工艺逐项对齐（模态语义、动效时序、动作控件、hover 节拍、Tooltip 覆盖、
  内建文案本地化、选择态、键盘语义、Toast 生命周期、危险菜单项）。
- D1 续：tooling 特性门控 / LTO 实验，把 zip 压到 ≤28 MB、installer ≤20 MB。
- D2：空载复测三壳同协议性能（首帧、外部可见、RSS、空闲 CPU、执行路径）。
- 既有边界不变：Office 版式还原、Markdown WYSIWYG、编辑器 LSP/Minimap/吸顶、PDF 多文档标签、
  macOS/Linux 发布、Authenticode、NVDA/IME 真机；B4 编辑器深度按独立评估。
