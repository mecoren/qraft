# Qraft 三壳对比报告：Tauri / GPUI / Rune


> **2026-12-20 第 52 轮追加（Rune）**：Rune 恢复 7 档主题（System / Obsidian / Deep Sea / Twilight / Emerald Night / Daylight / Custom）、Custom 强调色（hex + 12 预设色块）、系统字体枚举、5 档字号与 5 档字重，U1 由 5.5 → **10**，UI 表现力折算 22.20 → **24.00**，总分 83.45 → **85.25**（Tauri 88.55 / Rune 85.25 / GPUI 82.20 / NSH 77.85）；JSON 表格排序/CSV/TSV、JSON 历史固定/删除/清空、JSON 文档标签固定/重命名/关闭确认、证书/公钥 DER 输入与私钥元数据、文本比较相似度/隐藏未变更/行内高亮、全局搜索字段锚点已补齐；测试 **558 passed / 2 ignored**、parity 23/23。`scripts/four-shell-scorecard.mjs` 已同步到该快照。
>
> 下文 §0–§5 为第 37–45 轮历史快照（含旧包体/旧内存/旧测试数口径）；**最新读数与评分以上段和 `four-shell-scorecard.mjs` 为准**。

> 版本 **0.3.8** · Tauri 参考基线 · GPUI 第 32 轮 · Rune 第 41 轮 · 2026-12-17 刷新
>
> 评分对象是 **Qraft 三壳的当前交付状态**，不是 Tauri / GPUI / Rune 三个框架的理论上限。Tauri 是参考基线，但基线项也可能低于 10 分；所有分数都对应第 2 节的锚点与第 5 节的证据。
>
> **第 37 轮刷新口径**：Tauri 与 GPUI 列沿用 2026-12-15 快照；Rune 列按第 37 轮代码与实测重新校对
> （PDF 改用 GPUI 共享真源并补签名域/页码范围、Markdown 白名单内联 HTML 已接线、popout 80ms 状态槽、
> 工作表 2000 行虚拟化、版本文档口径校正），因此 Rune 的 U2/U3/F3 与总分上调，过期的旧描述已删除。
>
> 本报告是评分快照；§7 计划的执行状态见 [`docs/three-shell-delivery-status.md`](./three-shell-delivery-status.md)，三壳同协议性能读数见 `docs/performance-baseline.md` 的「三壳同协议」节。
>
> **第 38 轮追加**：Rune 发布构建排除 `tooling` 后 exe 73,591,296 B（70.18 MiB）、便携 zip 28,306,870 B（27.0 MiB）、
> NSIS 安装器 20,923,763 B（19.95 MiB），首次同时进入 ≤28MB / ≤20MB 预算；P4 5→7，运行时性能 7.60→8.00，
> 总分 7.35→7.47。Argus 工艺首批（模态焦点陷阱与归还、动效时序、选择态、内建文案本地化、历史/侧栏键盘、
> 危险菜单项、Tooltip/按压补全）已落地，测试 465→471。GPUI 第 32 轮（gpui-kit 1.0 / 官方 gpui 0.3.0）后
> parity 为 18/18、GPUI 测试 648、release 资产 84.01MB exe / 29.44MB zip / 21.06MB Setup；本步压缩后为
> 28.35MB zip / 20.11MB Setup；随后应用「壳 opt-level=s + 依赖 opt-level=2 + fat LTO」体积档后
> exe 70.01MB / zip 24.88MB（≤26MB target）/ Setup 18.03MB（≤20MB target），见 `65-size-profile.md`；第 33 轮台账复核后
> 状态分布更新为 **已实现 700 / 降级 405 / 砍掉 162**；截至 2026-12-17 第三轮为 **已实现 712 / 降级 399 / 砍掉 156**。第 3 节性能分数沿用第 31/30 轮空载评分快照，
> 第 32/38 轮受同机编译负载污染的启动与空闲 CPU 读数待 P0-2 空载复测定稿后重评。Rune 第 39 轮（PDF 多文档）
> pinned 82bf8554 重建后 exe 73,852,928 B（70.43 MiB）/ zip 28,364,587 B（27.05 MiB）/
> Setup 20,967,449 B（19.996 MiB），均保持预算内。

> **第 40 轮追加（2026-12-17）**：desktop-rune 升级到上游最新 `dev` 快照 `03ac00b07`（旧 `82bf8554`，
> 1814 提交；第一方 `rune-window` / `rune-layout` / `rune-svg`，`Cargo.lock` 7665→4958 行）。修复新布局下
> `equal_columns` 子项 `w_full()` 引起的欢迎页/设置网格单列回归并加 2 个 headless 布局测试；PDF 无头场景改同步
> 加载恢复表单/标注/连续页场景。测试 **480 passed / 2 ignored**；fat LTO 后 exe 72,517,632 B（69.16 MiB）、
> 便携 zip 28,925,765 B（27.59 MiB ≤28）、NSIS Setup 21,462,062 B（20.47 MiB，≤24MB 门禁；旧 20MiB 软目标
> 超出 0.47MiB）；性能读数受 100% 外部负载污染未定稿。

> **第 41 轮追加（2026-12-17）**：desktop-rune 续升最新上游 `dev` 快照 `bd587424`（补 `retained-paint` /
> `partial-damage` / `text-full`）；Office 补齐多文档标签（同路径复用刷新、每标签工作表/幻灯片/Word 编辑态与
> 单元格编辑矩阵、关闭相邻激活、`Ctrl+Tab`/中键关闭、自动滚入）；PDF 标签补 `Ctrl+Tab`/Enter/中键关闭/
> 自动滚入/截断提示并把工具条改为可换行（1200 宽下不再裁掉连续页与缩放控件）；搜索替换/设置按钮按键语义收尾，
> Office 虚拟列表消除滚动整树重建警告。测试 **483 passed / 2 ignored**；release 产物与复验读数见
> `prd/rune-migration/34-round41-verification.md`。

> **第 43 轮追加（2026-12-18）**：desktop-rune 升级到上游 `dev` 最新快照 `3132d20`（会话初 `78e03cdc`，收尾时上游再推进 114 提交后续升；接续 `1482c1f`：`rune-host`
> 抽取、`rune-kit` gutter markers、DX12 命令池/错误上报、布局滚动容器 min-content 宽度修复、文本 wrap-cache 性能等），并在 main 入口接入
> `rune::is_headless()`（无头验证绕过单实例锁）；主窗口与 popout 改走不透明 CPU-first（`CpuFirst::Only`）以规避新版 DX12 合成路径在 AMD 驱动上触发后台线程空转（GPU 路径 idle CPU ~100%）；Markdown 工作区补齐多文档标签
> （固定/重命名/中键关闭/脏关闭三选确认/标签跨启动持久化）、源码·分屏·预览三视图、五套预览主题、大纲导航与
> 定位、统一状态栏、富文本/HTML 源码复制与安全导出、`Ctrl+N/W/Tab/Shift+S`；源码编辑器迁至 `CodeEditor` 固定视口
> 滚动并修复长文溢出。测试 **491 passed / 2 ignored**（+7 新增用例）；46 工具/52 场景无头渲染全通过。编辑器
> Minimap/吸顶/缩进参考线仍受上游 `CodeEditor` 绘制钩子限制；详见 `prd/rune-migration/36-round43-verification.md`。

> **第 44 轮追加（2026-12-19）**：desktop-rune 续升上游 `dev` 最新快照 `774adeac`（会话初 `3132d20` → `5b19093e` → 收尾再升 38 提交：markdown/特性门控/ColorSpan/ink cache/UIA/GPU 池化/文本换行修复）；按 Tauri 基准补齐 TOML/CSV/Cron/IPv4/正则/比较/颜色/文件夹/JSON 数组表核心选项与形态，编辑器右键补复制路径/资源管理器显示，命令面板补弹出当前工具；修复 Markdown 900/800 宽工具条孤行与视口溢出，新增整窗拖放反馈与按钮键盘激活；测试 **505 passed / 2 ignored**（+14）。仍保留的差距：编辑器本地历史弹窗/标签对比、文本比较多文档与交换两侧、重复检测表格/导出、搜索字段索引/锚点/逐文件替换、图片工具剪贴板粘贴、单实例文件转发、设置 7 主题/自定义强调色（Linear 重构后收为明暗外观并已校正 README 口径）；详见 `prd/rune-migration/37-round44-verification.md`。

## 0. 结论先行

| 维度 | Tauri | GPUI | Rune | 判定 |
| --- | ---: | ---: | ---: | --- |
| UI 表现力（6 项） | **9.50** | 7.33 | 6.83 | GPUI 的壳层/主题/保真已达到或局部超越 Tauri；富内容、编辑器、可访问性仍**明显落后**。Rune 壳层接近对齐，富内容与编辑器仍有结构差距。 |
| 功能覆盖度（6 项） | **10.00** | 8.17 | 7.67 | 三壳都是 46/46 工具注册；GPUI **基本对齐、局部落后**；Rune **覆盖对齐，文档深度仍落后**。 |
| 运行时性能（5 项） | 7.40 | **8.20** | 8.00 | GPUI 在内存/空闲 CPU/执行路径上**超越**，但启动与包体落后；Rune 内存/CPU/包体达标，首帧仍待空载复测、平台单一。两者都是**互有胜负，不是全面超越**。 |
| **总分（17 项）** | **9.06** | **7.88** | **7.47** | Tauri 仍是默认发布壳与参考实现；GPUI 是最接近的替代壳；Rune 是 Windows 专用的轻量原生壳。 |

一句话结论：

- **GPUI 没有全面对齐/超越 Tauri。** 它赢在原生 GPU、内存、空闲 CPU 与直接执行路径；输在富文档、Markdown WYSIWYG、编辑器语言服务、可访问性、安装包体积与多平台实机验证。
- **Rune 也没有全面对齐/超越 Tauri。** 它的窗口出现很快、空闲 CPU 为 0，PDF 表单/标注/签名域识别与页码范围提取已与 GPUI 共享真源，发布包维持 zip ≤28MB 与 Setup ≤24MB 门禁预算（第 41 轮 Setup 20.76MiB 略超旧 20MiB 软目标）；但 Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap、多平台仍是硬边界。
- **Tauri 仍是默认的多平台发布壳与文档工作流参考。** GPUI 也有六平台便携归档，但 macOS/Linux 只有 CI 编译/测试；Rune 只发 Windows x64。

### 0.1 第 37 轮校正的事实

1. **Rune 的 PDF 表单/标注不只是“已有”，而是与 GPUI 同一实现。** 第 37 轮起 Rune 以 `#[path]` 复用
   `apps/desktop-gpui/src/logic/{pdf_form,pdf_overlay,pdf_edit}.rs`，删除自研 940 行
   `apps/desktop-rune/src/logic/pdf_edit.rs`；新增 `FieldKind::Signature`/`Button` 只读识别、
   单选/按钮标志位修正（`1<<15`/`1<<16`）、`/Ff` 继承、fully-qualified 域名、只写变更域、逐域错误
   与页码范围提取（`1-3,5,8-`）。GPUI 共享模块的 13 个单测随 Rune 运行，Rune 另加
   `pdf_form_state_uses_shared_model_and_signature_is_read_only` 与
   `truncated_sheet_rejects_cell_edit`；`cargo test` **465 passed / 2 ignored**。
2. **旧版发现的过期描述已在本轮删除。** Markdown 内联 HTML 自第 27 轮起按白名单转换
   （`apps/desktop-rune/src/logic/html.rs:11`，接线于 `ui/documents.rs:1882`）；popout 自 P1-2 起用
   `SYNC_SLOT` 80ms 同步并回写关闭态（`app.rs:108,116,927-965`）；工作表上限是
   `MAX_SHEET_ROWS=2000` / `MAX_SHEET_COLS=100` 且虚拟滚动（`logic/office.rs:20`），不是 200 行；
   自定义强调色为 8 色预设（`ui/settings.rs:318-370`），不是“无证据”。
3. **交付门禁当前为绿。** 本轮复跑：`node scripts/check-gpui-parity.mjs` → **18/18**，
   `node scripts/check-rune-parity.mjs --release` → **23/23**，`git status` 干净；旧
   `87d17dd` 上的 i18n 生成物过期已在 P0-1 生成后修复。

## 1. 口径与限制

### 1.1 评分口径

- 每项 1–10 分，分数越高越好；10 分不自动给 Tauri，只有达到该项 9–10 锚点才给。
- **UI 表现力**衡量“用户能看到、能操作、能读到的界面能力”，包括主题、壳层、富内容、编辑器、可访问性、保真证据。
- **功能覆盖度**衡量“工具与系统能力是否真正可用”，不以注册数量代替能力深度。
- **运行时性能**衡量“同机 release 构建的用户可感性能与交付成本”，包括启动、内存、空闲 CPU、包体/平台、执行路径。
- 证据等级：
  - **A**：当前版本代码或本轮实测；
  - **B**：项目验收/性能文档中的测量记录（本轮未复跑）；
  - **C**：官方文档或架构推断，未在本机实测。

### 1.2 不可比项与限制

- **性能读数不是同一协议、同一时段测的。** Tauri 的 164ms 是 2026-09-12 的热缓存进程→主窗口读数；GPUI 的 298ms 是 2026-12-15 的外部可见中位数、249ms 是首帧中位数；Rune 的 64–81ms 是进程→窗口、331–379ms 是应用内首帧（第 23 轮）。不能直接相减，也不能把“窗口出现”当成“内容可用”。P0-2 计划统一协议复测。
- **Tauri 内存必须两种口径都报。** 主进程 33.2MB 满足 PRD 的“空闲内存 <150MB”；但用户实际进程树还要加 WebView2 约 350MB，合计约 383MB。本报告 P2 用全进程树评分，同时在证据表保留主进程口径。
- **Rune 最新 RSS 没有在第 36 轮复测。** 最近一次明确读数是第 30 轮 83.1/83.4/84.3MB；第 19–20 轮曾出现 128–138MB（引入 hayro 页面栅格化与 KaTeX 资产后），不能把两个时期混用。第 36 轮只有 headless 场景与启动阶段读数。
- **可访问性三项都没有完成 NVDA/IME 实测。** 因此 U5 没有任何一壳进入 9–10；Tauri 的 7 分来自 DOM/ARIA + Radix 原语的架构优势，不是实测通过。
- **macOS/Linux 真机未验证。** GPUI 的 macOS/Linux 只由 CI 编译 + `cargo test`；Rune 只发布 Windows x64；Tauri 有 6 平台/架构发布资产。
- **46/46 是注册覆盖，不是能力平价。** GPUI 台账 1267 行中仍有 401 行降级、156 行砍掉；Rune 的 PDF/Office/编辑器边界见 §5.2。

## 2. 评分规则（17 项，逐项锚点）

### 2.1 UI 表现力（6 项）

| 子项 | 1–3 | 4–6 | 7–8 | 9–10 |
| --- | --- | --- | --- | --- |
| **U1 主题与视觉 token** | 少于 3 套主题，颜色硬编码，无亮/暗切换 | 3–5 套主题，语义 token 不完整，无自定义强调色/字体设置 | 7 套主题 + 亮/暗 + 字体设置；token 基本完整，但缺自定义实时取色或存在 token 漂移 | 7 套主题 + 亮/暗 + 自定义实时取色 + 字体/字号 + 语义 token 与参考一致 + 生成物校验 |
| **U2 壳层交互** | 缺侧栏/命令面板/设置等核心壳层 | 五页可用，但缺全局搜索/popout/快捷键/历史/扩展中的多项 | 五页 + 命令面板 + 全局搜索 + popout + 快捷键；存在跨窗状态同步/快捷键覆盖等单项缺口 | 全壳层 1:1，含菜单键盘操作、popout 状态回写、历史/扩展/Toast/剪贴板检测 |
| **U3 富内容渲染** | 纯文本，无文档渲染 | 仅 PDF 位图或 Office 只读，Markdown 源码+预览，缺表单/标注/版式 | PDF 位图+表单/标注+提取/合并，Markdown Mermaid/KaTeX，Office 可编辑但无版式还原；无 WYSIWYG/完整 HTML | WYSIWYG + 完整 HTML + Mermaid/KaTeX + PDF 表单/标注/提取/合并 + Office 版式还原 |
| **U4 编辑器体验** | 纯 textarea | 语法高亮 + 查找替换 + 多光标；缺折叠/补全/大文件 | + 折叠/补全/hover/大文件只读；缺 LSP/Minimap/吸顶 | Monaco 级：LSP/语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件 |
| **U5 可访问性与输入** | 无可访问性树/键盘路径，IME 未验证 | 有 AccessKit/role/label 接线，但 NVDA/IME 清单未执行；键盘路径部分 | DOM/ARIA + 原语键盘语义，NVDA 未执行；焦点环/高对比/缩放有证据 | NVDA + IME + 高对比 + 缩放全部实测通过 |
| **U6 视觉/交互保真证据** | 无视觉基线 | 少量手工截图 | 多页面/多宽度截图 + 静态 parity 检查；无量化阈值 | 参考基线 + 像素/RMSE 阈值 + CI 门禁 + 文本密度校正 |

### 2.2 功能覆盖度（6 项）

| 子项 | 1–3 | 4–6 | 7–8 | 9–10 |
| --- | --- | --- | --- | --- |
| **F1 工具注册/目录一致** | <80% 工具注册 | 80–95% | 96–99% | 100% + ID/版本/i18n 一致性门禁 |
| **F2 工具能力深度** | 多个核心工具不可用/大量 stub | 核心工具可用，但 >50% 子能力降级/砍掉，或关键工作流缺失 | 所有工具可用，30–50% 子能力降级/砍掉，边界有文档 | ≤30% 子能力降级/砍掉，核心工作流完整 |
| **F3 文件/文档工作流** | 纯文本/无文件工作流 | PDF 位图 + Office 只读；无表单/标注/版式 | PDF 表单/标注/提取/合并/多文档标签/连续多页虚拟化 + Office 编辑/多文档 + 大文件 + 文件关联；缺版式/签名编辑 | 全文档工作流：PDF 表单/标注/提取/合并 + Office 版式还原 + 大文件 + 文件关联 |
| **F4 系统集成** | 无更新器/文件关联 | 有更新器或关联之一；无签名/单实例/窗口态 | 更新器 + 验签 + 关联 + 单实例/窗口态；缺签名/公证/多平台 | 更新器 + 验签 + 关联 + 单实例/窗口态 + 多平台发布；签名/公证作为外部 gate |
| **F5 持久化/数据兼容** | 无持久化/迁移 | 自有配置，无导入 | 自有配置 + 一次性导入/兼容，文档化 | 双向兼容/迁移测试 + 已发布格式不破坏 |
| **F6 i18n/文档覆盖** | 仅中文 | 中英部分 | 2342 keys 中英 + 生成物/目录/关于；存在生成物过期或接线缺口 | 全量中英 + CI 扫描 + 双更新日志 + 文档 |

### 2.3 运行时性能（5 项）

| 子项 | 1–3 | 4–6 | 7–8 | 9–10 |
| --- | --- | --- | --- | --- |
| **P1 冷启动可用** | >600ms | 300–600ms | 180–300ms | ≤180ms |
| **P2 空闲内存（全进程树）** | >350MB | 200–350MB | 100–200MB | ≤100MB |
| **P3 空闲 CPU** | >3% | 1–3% | 0.5–1% | ≤0.2% |
| **P4 安装包/平台矩阵** | >40MB 安装包或 1 平台 | 20–40MB，1–2 平台 | 15–20MB，3–4 平台 | ≤15MB，≥5 平台/架构 + 更新器 |
| **P5 执行/数据路径** | >500ms@1MB 或 >5ms 小输入 | 100–500ms@1MB 或 2–5ms 小输入 | 30–100ms@1MB 或 0.5–2ms 小输入（端到端） | ≤30ms@1MB 或 ≤0.2ms 小输入，且无 IPC |

## 3. 完整评分表

| # | 子项 | Tauri | GPUI | Rune | 评分依据（项目证据 + 官方文档） | 证据 |
| --- | --- | ---: | ---: | ---: | --- | --- |
| U1 | 主题与视觉 token | **10** | 9 | 8 | Tauri：7 套 OKLCH palettes + `data-palette` + Custom 主题；GPUI：生成 7 palettes、2342 keys、Custom accent/字体；Rune：7 套主题卡 + 不透明 CPU-first（Mica 因 AMD 驱动空转暂回退）+ 字体字重 + Custom 8 色强调色预设（实时生效并持久化，无自由取色）。 | A/B |
| U2 | 壳层交互 | **10** | 9 | 9 | Tauri：五页 + 命令面板 + 全局搜索 + popout + 快捷键 + 剪贴板检测；GPUI：同五页与 popout，`state/shared.rs` 有 popout 关闭回写钩子；Rune：五页/面板/搜索/popout 齐全，popout 用 `SYNC_SLOT` 80ms 状态槽实时同步并回写关闭态（P1-2 DONE），菜单键盘/快捷键走 rune-kit。 | A/B |
| U3 | 富内容渲染 | **10** | 7 | 7 | Tauri：TipTap WYSIWYG + pdf.js 表单/标注 + Office 版式 + Mermaid/KaTeX；GPUI：PDF 连续多页虚拟化 + 表单/标注/提取/合并、Mermaid/KaTeX、白名单内联 HTML，但 Office 不还原版式、无 WYSIWYG；Rune：PDF 页面位图/共享表单与标注（含签名域只读、页码范围提取/合并）、Mermaid/KaTeX、白名单内联 HTML 转换；Office 网格 2000 行 × 100 列虚拟化、可编辑但不还原版式，无 WYSIWYG。 | A/B |
| U4 | 编辑器体验 | **10** | 7 | 6 | Tauri：Monaco + ts/css/html 语言 worker + Minimap + 吸顶 + 折叠 + 多光标；GPUI：语法高亮/多光标/折叠/查找替换/词级补全/hover/Minimap/吸顶/括号配对着色/>20MB 只读，无 LSP 语义补全；Rune：多标签/语法高亮/多光标/查找替换/编码/大文件，无 LSP/Minimap/缩进参考线，查找条非 Monaco 级。 | A/B |
| U5 | 可访问性与输入 | **7** | 4 | 4 | Tauri：DOM/ARIA + Radix 原语，NVDA 未执行；GPUI：AccessKit/aria/UIAutomation 已接线，`evidence/a11y-ime-checklist.md` 未执行；Rune：`rune` accessibility feature 约 140 role/label，NVDA/IME 未执行。三者都没有 9–10 的实测证据。 | B/C |
| U6 | 视觉/交互保真证据 | **10** | 8 | 7 | Tauri 是参考基线；GPUI 有多宽度（1216×808/900×600）截图、工具页/浮层/popout 核对与静态 parity；Rune 有 headless 截图与常量对齐，但自动化门禁少于 GPUI。两者都不是像素等价。 | B |
| F1 | 工具注册/目录一致 | **10** | 10 | 10 | 三壳均 46/46；`check-gpui-parity`、`check-rune-parity`、`tool-catalog.ts` 一致。F1 是门槛项，不构成差异。 | A |
| F2 | 工具能力深度 | **10** | 7 | 6 | Tauri 为完整参考；GPUI 台账 1267 行：已实现 712 / 降级 399 / 砍掉 156，其中工具行 619：已实现 359 / 降级 253 / 砍掉 7（42.0% 子能力降级/砍掉）；Rune 46 工具可用，PDF/JSON/正则等已与 GPUI 共享真源，但 Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap 等仍为边界。 | A/B |
| F3 | 文件/文档工作流 | **10** | 8 | 8 | Tauri：PDF 表单/标注/提取/合并 + Office 版式 + >20MB 大文件 + 40 扩展名关联；GPUI：同 PDF 能力（含签名域只读）+ 多文档标签 + docx 段落编辑/xlsx 单元格编辑导出，缺版式；Rune：与 GPUI 共享 PDF 表单/标注/提取/合并/页码范围实现（含签名域只读、只写变更域、逐域错误）+ 第 39 轮多文档标签/脏关闭确认/合并全部/提取新标签 + Office 网格/段落写回 + 工作表截断只读 + >20MB 大文件只读视图 + 40 扩展名关联，缺版式。 | A/B |
| F4 | 系统集成 | **10** | 8 | 7 | Tauri：更新器 + minisign + 40 HKCU 关联 + 单实例 + 窗口态；GPUI：复用 Tauri `latest.json` + NSIS 验签、40 关联、单实例、窗口态，未签名；Rune：下载/验签/安装官方包、40 关联、不透明 CPU-first 窗口、窗口态，未签名、仅 Windows。签名/公证是三者共同外部阻塞，不计相对分差。 | A/B |
| F5 | 持久化/数据兼容 | **10** | 8 | 7 | Tauri：`config.json` + `history.jsonl` + localStorage 已发布契约；GPUI：首次从 Tauri localStorage/config 导入，之后 `prefs.json`；Rune：独立 `%APPDATA%\cn.wait.qraft.rune`，支持跨壳只读导入，history 同字段，但不双向。 | A/B |
| F6 | i18n/文档覆盖 | **10** | 8 | 8 | Tauri：2342 keys + en sweep + 双更新日志；GPUI：2342 keys/生成目录/关于（第 32 轮复跑生成物一致 18/18）；Rune：46 工具双语 + 生成物一致（第 37 轮 release 23/23）+ 双更新日志。 | A/B |
| P1 | 冷启动可用 | **10** | 7 | 5 | Tauri 164ms（热缓存，进程→主窗口）；GPUI 298ms 外部可见/249ms 首帧；Rune 331–379ms 应用内首帧，64–81ms 只是进程→窗口。 | B |
| P2 | 空闲内存（全进程树） | **3** | 9 | 9 | Tauri 主进程 33.2MB + WebView2 约 350MB ≈ 383MB；GPUI 64.4MB 单进程；Rune 83.1–84.3MB（第 30 轮，中位 83.4；第 36 轮未复测）。 | B |
| P3 | 空闲 CPU | **6** | 10 | 10 | Tauri 0.5–1.4%；GPUI 0%；Rune 0%。 | B |
| P4 | 安装包/平台矩阵 | **10** | 6 | 7 | Tauri Windows x64 Setup 13.80MB / zip 15.80MB，6 平台/架构资产；GPUI Setup 18.03MB / zip 24.88MB（体积档达成 zip/Setup target；exe 70.01MB），Windows 发布，macOS/Linux 仅 CI；Rune Setup 21.77MB / zip 29.34MB（第 41 轮 dev bd587424 + fat LTO，exe 70.03MiB），仅 Windows x64。 | A/B |
| P5 | 执行/数据路径 | **8** | 9 | 9 | Tauri 小输入 0.59–0.79ms 端到端、1MB IPC 17.9–28.8ms；GPUI 小输入 0.09–0.12ms、1MB 37.3ms（直连 executor）；Rune 与 GPUI 共用 `qraft-core`，无 IPC。 | A/B |
| | **总分/均分** | **154 / 9.06** | **134 / 7.88** | **127 / 7.47** | 17 项等权平均；分数是锚点判断，不是脚本生成。 | |

## 4. 分维度结论

### 4.1 UI 表现力：GPUI 7.33，Rune 6.83，Tauri 9.50

**GPUI：壳层/主题/保真“对齐 + 局部超越”，富内容/编辑器/可访问性“明显落后”。**

- 对齐/局部超越：7 套主题、2342 keys、Custom accent、字体设置、滚动条/动效/工具卡/命令面板/全局搜索/设置/关于/popout 都已落地；多宽度截图与 parity 静态检查覆盖了 46 工具与 4 个浮层；PDF 连续多页虚拟化与 68/32 布局、Markdown 多文档标签右键菜单/重命名/关闭确认/首次示例/状态栏均已补齐。
- 明显落后：没有 TipTap 级 WYSIWYG；Markdown 只有源码 + 受限预览（已补多文档/大纲/排版主题/富文本复制/状态栏，Mermaid/KaTeX 已补，内联 HTML 仅白名单）；Office 不还原版式；编辑器没有 LSP 语义补全（Minimap/吸顶/括号配对着色已补齐）；AccessKit 虽接线但 NVDA/IME 未实测。
- 结论：**不能写“UI 全面对齐”，只能写“壳层与主题对齐，富内容/编辑器/可访问性仍有结构性差距”。**

**Rune：壳层/主题“接近对齐”，富内容/编辑器/可访问性仍有结构差距。**

- 对齐：7 套主题卡 + 8 色自定义强调色、不透明 CPU-first 表面（Mica 暂回退）、字体字重、五页壳层、命令面板、全局搜索、popout（80ms 状态槽）、167ms 侧栏动画、共享 PDF 表单/标注（含签名域只读、页码范围提取）、Markdown Mermaid/KaTeX 与白名单内联 HTML 转换、Office 2000 行 × 100 列虚拟化网格。
- 落后：Office 不还原版式；Markdown 无 WYSIWYG；编辑器无 LSP/Minimap/缩进参考线，查找条非 Monaco 级；Accessibility 有 role/label 但未 NVDA/IME 实测；浮层已补模态焦点陷阱、Esc 关闭与焦点归还（第 38 轮），Toast 退场生命周期与拖拽反馈等剩余工艺项仍在收口。
- 结论：**壳层视觉接近 Tauri，但“UI 表现力”不能只看壳层；富内容与编辑器仍是明显短板。**

### 4.2 功能覆盖度：GPUI 8.17，Rune 7.67，Tauri 10.00

**GPUI：覆盖完全对齐，能力深度基本对齐、局部落后。**

- 46/46 工具注册、46/46 台账覆盖；PDF 表单/标注/提取/合并、docx 段落编辑、xlsx 单元格编辑导出、40 扩展名关联、更新器/单实例/窗口态都已交付。
- 落后项集中在文档保真（Office 版式、PDF 签名域编辑/外观流重建）、Markdown WYSIWYG/完整 HTML、编辑器 LSP 语义补全、macOS/Linux 实机与签名，以及 `CAP-UPSTREAM-01` 的 Argus 私有 GPUI 补丁缺口。
- 台账仍有 401 降级 + 156 砍掉，说明“46/46”不等于“46 个工具都达到 Tauri 深度”。

**Rune：覆盖完全对齐，文档深度仍落后。**

- 46/46、42/42 快捷键、483 测试（+2 ignored）、PDF 表单/标注/提取/合并/页码范围/签名域只读 + 第 39 轮多文档标签（同路径复用/每标签状态/脏关闭确认/合并全部/提取到新标签）+ 第 41 轮标签键盘 `Ctrl+Tab`/Enter 激活/中键关闭/激活自动滚入与可换行工具条都已具备，且与 GPUI 共用同一 PDF 纯逻辑模块；Office 第 41 轮补齐多文档标签（同路径复用刷新、每标签工作表/幻灯片/Word 编辑态/单元格编辑矩阵、关闭相邻激活）与 Tauri/GPUI 对齐；Markdown 内联 HTML 白名单转换、popout 80ms 同步、工作表截断只读/虚拟列表滚动重挂均已对齐。
- 但 Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap、macOS/Linux 发布仍是硬边界；Rune 的强项是 Windows 单平台轻量原生，而不是全功能文档工作流。
- 结论：**“覆盖对齐”成立；功能深度已向 GPUI 看齐，但“全面能力对齐”仍不成立。**

### 4.3 运行时性能：GPUI 8.20，Rune 8.00，Tauri 7.40

**GPUI：内存/CPU/执行路径超越，启动/包体/平台落后。**

- 超越：64.4MB 单进程 vs Tauri 约 383MB 全进程树；空闲 CPU 0% vs 0.5–1.4%；小输入 0.09–0.12ms 直连 executor，无 IPC。
- 落后：外部可见 298ms vs Tauri 164ms；Setup 20.93MB / zip 29.21MB vs 13.80/15.80MB；Windows 发布，macOS/Linux 仅 CI 编译。
- 结论：**性能是“部分超越”，不是“全面超越”。**

**Rune：空闲 CPU/全树内存超越，首帧/包体/平台落后。**

- 超越：空闲 CPU 0%；RSS 83.1–84.3MB（第 30 轮中位 83.4）；窗口出现 64–81ms（但内容未就绪）；与 GPUI 共用 `qraft-core`，无 IPC。
- 落后：应用内首帧仍需空载定稿（第 41 轮背景负载 69%→77% 采样中位 304.9ms，满足 550ms 门禁；第 38 轮 100% 负载污染中位 479.5ms）；仅 Windows x64；未签名；第 41 轮 RSS 中位 90.04MB（满足 100MB 门禁）。
- 包体：第 41 轮最新 dev `bd587424` + 排除 `tooling` + 裁 `embedded-fonts` + fat LTO + 7-Zip/NSIS 压缩后，exe 70.03MiB / Setup 20.76MiB / zip 27.98MiB（zip ≤28MB、Setup ≤24MB 门禁内；旧 Setup 20MiB 软目标 +0.76MiB）。
- 结论：**性能互有胜负；Rune 的“快”主要体现在窗口出现、空闲占用与包体达标，首屏首帧仍需空载定稿。**

## 5. 证据与测量

### 5.1 性能与交付读数

| 指标 | Tauri | GPUI | Rune | 口径/来源 |
| --- | --- | --- | --- | --- |
| 冷启动 | **164ms** | 298ms 外部可见 / 249ms 首帧 | 64–81ms 进程→窗口 / 331–379ms 应用内首帧 | `docs/performance-baseline.md`；`prd/gpui-migration/59-round31-verification.md`；`prd/rune-migration/01-acceptance.md` |
| 空闲内存 | 主进程 33.2MB；全树约 383MB | **64.4MB** | **83.4MB（区间 83.1–84.3）** | Tauri `performance-baseline.md`；GPUI 第 31 轮；Rune 第 30 轮 |
| 空闲 CPU | 0.5–1.4% | **0%** | **0%** | 同上 |
| Windows 安装器 | **13.80MB** | 18.03MB | **21.77MB**（20.76MiB） | GitHub v0.3.8 assets；GPUI 体积档；Rune 第 41 轮 |
| 便携 zip | **15.80MB** | 24.88MB | **29.34MB**（27.98MiB） | 同上 |
| 执行路径 | 小输入 0.59–0.79ms；1MB IPC 17.9–28.8ms | 小输入 0.09–0.12ms；1MB 37.3ms | 与 GPUI 共用 `qraft-core`，无 IPC | `docs/performance-baseline.md`；`crates/qraft-core/benches/tool_execute.rs` |
| 测试 | 191 文件 / 2222 用例 | 631 | 483（+2 ignored） | `42-parity-report.md`；GPUI 第 32 轮；第 41 轮 `check.sh` |
| 平台资产 | Windows x64/arm64、macOS x64/arm64、Linux x64/arm64 | 六平台便携归档；macOS/Linux 仅 CI 编译/测试 | Windows x64 | GitHub assets；`42-parity-report.md`；`28-round36-verification.md` |

### 5.2 功能边界

| 能力 | Tauri | GPUI | Rune |
| --- | --- | --- | --- |
| 工具注册 | 46/46 | 46/46 | 46/46 |
| PDF 表单/标注 | 有 | 有（`pdf_form.rs`/`pdf_overlay.rs`） | 有（与 GPUI 共享 `pdf_form.rs`/`pdf_overlay.rs`，第 37 轮） |
| PDF 签名域/多文档 | 未作为当前交付声明 | 签名域只读识别；多文档标签（`pdf_editor.rs`，第 32 轮，含键盘切换/中键关闭/ARIA 自动滚入） | 签名域只读识别；多文档标签（第 39 轮：同路径复用、每标签状态、脏关闭确认、合并全部、提取到新标签；第 41 轮补 `Ctrl+Tab`/Enter/中键关闭/自动滚入与截断提示） |
| Office 版式还原 | 有（docx-preview/SheetJS） | 无；docx 段落编辑、xlsx 单元格编辑导出 | 无；2000 行 × 100 列虚拟化网格（第 41 轮修复虚拟列表重挂警告）、截断表只读、段落/单元格写回导出；**多文档标签**（第 41 轮：同路径复用、每标签编辑态、关闭相邻激活、`Ctrl+Tab`/中键关闭） |
| Markdown WYSIWYG | 有（TipTap） | 无；源码 + 受限预览（Mermaid/KaTeX/白名单 HTML） | 无；源码 + 受限预览（Mermaid/KaTeX/白名单 HTML 转换） |
| 编辑器 LSP/Minimap/吸顶 | Monaco 语言 worker / Minimap / 吸顶 | 无 LSP 语义补全；有 Minimap/吸顶/括号配对着色/折叠/补全/hover | 无 LSP/Minimap/缩进参考线/补全；有折叠/多光标/编码/大文件只读；查找条自绘 |
| 文件关联 | 40 扩展名 | 40 扩展名 | 40 扩展名 |
| 更新器 | latest.json + minisign + NSIS | 复用 Tauri manifest + NSIS 验签 | 下载 + 验签 + 安装官方包 |
| 签名/公证 | Authenticode/公证未完成 | 未签名/未公证 | 未签名/仅 Windows |

### 5.3 当前交付门禁

| 检查 | 当前结果 | 说明 |
| --- | --- | --- |
| `node scripts/check-gpui-parity.mjs` | **通过 18/18** | 第 32 轮复跑；i18n 生成物一致 |
| `node scripts/check-gpui-ledger.mjs --strict` | 通过 | 1267 行；712 已实现 / 399 降级 / 156 砍掉 |
| `node scripts/check-rune-parity.mjs --release` | **通过 23/23** | 第 38 轮复跑；工具 46/46、快捷键 42/42、占位 0 |
| `git status` | 干净 | 第 37 轮各阶段提交后工作树干净 |

## 6. 最佳适用场景

### Tauri（默认发布壳 / 参考实现）

- 需要 **Windows + macOS + Linux** 全平台发布、自动更新、文件关联、最小安装包的用户。
- 需要 **文档工作流**：PDF 表单/标注、Office 版式、Markdown WYSIWYG、Mermaid/KaTeX、内联 HTML。
- 需要 **可访问性**（DOM/ARIA、屏幕阅读器、IME）与 Web 富文本生态的场景。
- 需要 **最小下载体积**（Windows Setup 13.80MB）与成熟打包/更新链路的场景。
- 结论：**Tauri 仍是 Qraft 的默认壳与发布基线；GPUI/Rune 不应取代它的多平台/文档定位。**

### GPUI（Windows 优先的原生性能壳）

- Windows x64 上追求 **原生 GPU 渲染、低内存、零空闲 CPU、长会话** 的用户；64.4MB vs Tauri 约 383MB 是实打实的差异。
- 需要 **大文件编辑器**、多光标、折叠、词级补全/hover、无 WebView 依赖的技术用户。
- 可接受 **源码 + 受限预览 Markdown**、Office 不还原版式、PDF 不重排版式/签名域只读的内部/技术场景。
- 不适合：依赖 WYSIWYG Markdown、Office 版式、PDF 签名域、NVDA/IME、macOS/Linux 实机的用户，直到对应 P1/P2 项完成。

### Rune（Windows 专用的轻量原生壳）

- Windows 10/11 x64 上需要 **极快窗口出现（64–81ms）、84MB RSS、0% 空闲 CPU、无 WebView** 的轻量场景。
- 需要 **PDF 表单/标注、Markdown Mermaid/KaTeX、多标签编辑器**，但不需要 Office 版式/WYSIWYG/LSP 的用户。
- 适合作为 **原生 UI 试验田/轻量发行版**：代码量约 36k 行（GPUI 约 101k 行），迭代成本低。
- 不适合：macOS/Linux 用户、Office 版式、NVDA/IME 关键场景、需要自由取色强调色或完整 WYSIWYG 的用户。

## 7. 改进计划（P0–P3）

### P0：交付门禁与口径统一（1–3 天）

| 项 | 改动 | 验收 |
| --- | --- | --- |
| P0-1 生成物一致性 | 运行 `node scripts/gen-gpui-i18n.mjs`（必要时 `gen-gpui-theme.mjs`），提交生成物；确认 Rune release 检查复用同一生成链 | `check-gpui-parity` **18/18**；`check-rune-parity --release` **23/23**；干净 checkout 上 CI 复跑通过 |
| **P0-2 三壳同协议性能基线** | 新增 `scripts/three-shell-perf.ps1`，统一记录进程→窗口、首帧、RSS 全进程树、空闲 CPU、installer/zip；复用 `gpui-argus-perf.ps1` 与 `perf-baseline.ps1` | 三壳各 3 轮中位数写回 `docs/performance-baseline.md`；不再混用“外部可见/首帧/首视图” |
| **P0-3 外部验证 gate** | 按 `docs/three-shell-external-validation.md` 执行：Windows Authenticode、macOS 公证、GPUI macOS/Linux 实机、GPUI/Rune NVDA + IME | 每行有 pass/fail + 证据；未通过前不写“全面对齐/可访问性对齐” |

### P1：高影响平价缺口（1–3 周）

| 项 | 改动 | 验收 |
| --- | --- | --- |
| **P1-1 GPUI popout 回写回归** | `apps/desktop-gpui/src/state/shared.rs` 已有 `PopoutClosedHook`；补“popout 编辑 → 关闭 → 主窗保留”的无头测试 | 无头测试 + 手工；主窗不丢输入 |
| **P1-2 Rune popout 共享状态** | 把 400ms 快照同步改为共享实体/状态槽（`apps/desktop-rune/src/app.rs`、`prefs.rs`） | **已落地**：`SYNC_SLOT` + epoch/origin，80ms 同步，关闭回写；`cargo test sync_` 4 passed（交付状态 DONE） |
| **P1-3 编辑器小缺口** | GPUI：Minimap/吸顶/括号配对着色/缩进参考线已交付（2026-12-17）；Rune：`tools/editor.rs` 仍待补折叠/缩进参考线/Minimap | 开关可用；600k 行大文件不回归；测试覆盖 |
| **P1-4 Rune Office 写回补齐** | `apps/desktop-rune/src/logic/office_export.rs` 补齐 xlsx 单元格编辑/导出、docx 表格/段落写回 | 3 个 golden 文件往返；不破坏原文件 |
| **P1-5 视觉回归 RMSE 门禁** | `scripts/gpui-capture.ps1` + 基线；GPUI/Rune 各 3 个页面 × 2 个宽度 | 非文本区域 RMSE ≤2.5%；超阈值 CI 失败 |

### P2：文档保真与平台（3–8 周）

| 项 | 改动 | 验收 |
| --- | --- | --- |
| **P2-1 Office 版式还原** | GPUI `logic/office*.rs` / Rune `logic/office*.rs` + `ui/documents.rs`：docx 分页/表格/图片，xlsx 列宽/合并单元格，pptx 版式 | 3 个 golden 文档 vs Tauri 截图；20MB 上限；不 panic |
| **P2-2 Markdown WYSIWYG/完整 HTML** | 若继续追 Tauri：富文本编辑器 + 完整 HTML 块；若不追：在 About/README 明确“源码 + 受限预览”是非目标 | 二选一必须书面化；不得用“已对齐”描述 |
| **P2-3 PDF 签名域/多文档** | `pdf_form.rs` / `pdf_edit.rs`：签名域只读识别、多文档标签/合并（GPUI 第 32 轮、Rune 第 39 轮均已交付） | 签名域不被破坏；多文档切换/合并无数据丢失 |
| **P2-4 平台矩阵** | GPUI macOS/Linux 实机 smoke + 签名；Rune macOS/Linux 可行性（rune 快照跨平台） | 6 平台资产或明确 Windows-only；安装/启动/更新各 1 次 |

### P3：性能与产品化（8+ 周）

| 项 | 改动 | 验收 |
| --- | --- | --- |
| **P3-1 冷启动收口** | GPUI 字体懒加载/启动路径；Rune GPU 初始化/签名减少 Defender 首扫 | GPUI 外部可见 ≤250ms；Rune 首帧 ≤300ms；Tauri 保持 164ms |
| **P3-2 包体收口** | strip、opt-level、资源裁剪；GPUI/Rune 共用资产审计 | GPUI zip ≤26MB / installer ≤20MB；Rune zip ≤28MB / installer ≤20MB；更新 `gpui-budgets.json` |
| **P3-3 可访问性** | GPUI AccessKit/UIAutomation 全树；Rune role/label 审计；CJK IME 组合输入 | NVDA 清单 + IME 清单通过；焦点不丢 |
| **P3-4 发布通道** | Tauri 作为默认 GitHub Release；GPUI/Rune 用 prerelease 单独发（参考 `multi-shell-release-channels`） | Latest 不被抢占；资产命名/更新 manifest 一致 |
| **P3-5 Tauri 内存策略** | WebView2 约 350MB 不可消除；把 GPUI/Rune 作为“性能版”可选下载，或在文档中明确 tradeoff | 产品决策 + 文档；不以主进程 33MB 代替全树口径 |

## 8. 风险与不可比项

1. **Rune 的构建依赖是本地/固定快照，不在 crates.io。** `apps/desktop-rune/Cargo.toml` 指向 `../../../.refs/rune`；仓库内 vendoring 约 185MB；GitHub CI 只能静态检查，正式编译依赖 rune-dev runner。跨平台发布前必须先解决可复现构建。
2. **GPUI 已升级到 `gpui-kit 1.1.0` 并启用 GPUI Fast 后端（`gpui-fast 0.1.24`，`Cargo.lock` 同时锁定官方 gpui 0.3.0、无 gpui-pre）。** Argus 的其余 `gpui-pre 0.3.15` 私有补丁未迁移，登记为 `CAP-UPSTREAM-01`：绘制期缩放改为淡入淡出/相对偏移、`hover_fills_in_place` 改为缓存 region 内重绘、content zoom 改为 rem 字号基准；原 `vendor/gpui_platform_windows` 按需帧补丁只适用于官方 gpui Windows 后端，GPUI Fast 后端起用后不再进入依赖图。性能/视觉终态以本轮验收实测为准，不沿用历史读数。
3. **签名/公证是三者共同的外部阻塞。** Tauri 的 updater 有 minisign，但 exe/安装器 Authenticode 未签；GPUI/Rune 同样未签。NVDA/IME、macOS/Linux 实机也未完成。任何“全面对齐”结论都必须等 P0-3。
4. **性能数字的时段/协议不一致。** 本报告已标注每个读数的口径；在 P0-2 完成前，不应把 164ms、298ms、331–379ms 直接排序成“谁快 2 倍”。
5. **46/46 注册与测试数量不是能力平价。** GPUI 401 降级/156 砍掉、Rune 的 Office/编辑器边界、Tauri 的 WebView2 内存，都是注册数看不到的差异。

## 附录 A：官方文档

- Tauri 架构（WebView、系统 webview、体积取舍）：<https://v2.tauri.app/concept/architecture/>
- Tauri 更新器：<https://v2.tauri.app/plugin/updater/>
- Tauri 系统托盘：<https://v2.tauri.app/learn/system-tray/>
- Tauri 配置参考（文件关联等）：<https://v2.tauri.app/reference/config/>
- GPUI（Zed 的 GPU 加速 UI 框架）：<https://docs.rs/gpui/latest/gpui/>
- gpui-kit（Qraft 使用的封装，1.0.0）：<https://docs.rs/gpui-kit/latest/gpui_kit/>
- Rune（原生 GPU 渲染、自有 renderer/text/layout/springs、headless）：<https://github.com/anomalyco/rune>
- Rune Kit：<https://github.com/anomalyco/rune/tree/dev/crates/rune-kit>

## 附录 B：项目证据路径

| 主题 | 路径 |
| --- | --- |
| 工具目录/注册 | `apps/desktop-tauri/src/lib/tool-catalog.ts`、`apps/desktop-tauri/src/tools/registry.ts`、`apps/desktop-gpui/src/tools/`、`apps/desktop-rune/src/catalog/` |
| GPUI 总报告 | `prd/gpui-migration/42-parity-report.md` |
| GPUI 第 31 轮验收 | `prd/gpui-migration/59-round31-verification.md` |
| GPUI 台账/能力决策 | `prd/gpui-migration/01-ui-parity-inventory.md`、`prd/gpui-migration/04-capability-decision-table.md` |
| GPUI PDF/Office | `apps/desktop-gpui/src/logic/pdf_form.rs`、`pdf_overlay.rs`、`office_edit.rs`、`office_export.rs` |
| GPUI i18n 生成物 | `apps/desktop-gpui/src/i18n/generated/zh_cn.rs`、`en_us.rs` |
| Rune 对齐报告 | `prd/rune-migration/parity-report.md` |
| Rune 验收/边界 | `prd/rune-migration/01-acceptance.md`、`prd/rune-migration/28-round36-verification.md` |
| Rune PDF 表单/标注 | `apps/desktop-rune/src/logic/pdf_edit.rs`、`apps/desktop-rune/src/tools/documents.rs`、`apps/desktop-rune/README.md` |
| Rune Office | `apps/desktop-rune/src/logic/office_export.rs`、`apps/desktop-rune/src/ui/documents.rs` |
| 性能基线 | `docs/performance-baseline.md`、`scripts/gpui-budgets.json`、`scripts/gpui-argus-perf.ps1` |
| 外部验证 | `docs/three-shell-external-validation.md` |
| 发布资产 | GitHub `v0.3.8` release assets；`apps/desktop-tauri/src-tauri/tauri.conf.json` |
| 依赖/版本 | `apps/desktop-gpui/Cargo.toml`（gpui-kit 1.0.0）、`apps/desktop-rune/Cargo.toml`（rune 快照） |

---

**最终判定：**

- **GPUI vs Tauri**：UI **未全面对齐（壳层/主题对齐，富内容/编辑器/可访问性明显落后）**；功能 **基本对齐、局部落后**；性能 **部分超越（内存/CPU/执行路径），启动/包体/平台落后**。总分 **7.88 vs 9.06**。
- **Rune vs Tauri**：UI **未全面对齐（壳层接近，富内容/编辑器/可访问性仍有结构差距）**；功能 **覆盖对齐，文档深度仍落后**；性能 **部分超越（内存/CPU/执行路径/包体达标），首帧待空载定稿、平台单一**。总分 **7.47 vs 9.06**（第 38 轮刷新）。
- **没有任何一壳在当前版本“全面超越 Tauri”。** Tauri 仍是默认发布壳；GPUI 是最接近的原生性能替代；Rune 是 Windows 专用的轻量原生壳。

> **第 45 轮追加（2026-12-19）**：desktop-rune 续升上游 `dev` 最新快照 `e3e36f92`（相对上轮 `774adeac` +58 提交），收口第 44 轮登记的可落地差距：文本比较多文档标签/交换两侧/持久化、重复检测结果表/统计/去重/TSV、文件夹分析结构化报告与搜索分组、编辑器本地文件历史/恢复/对比/标签对比、全局搜索字段索引/逐文件替换/分页、图片工具剪贴板粘贴、单实例文件参数转发；最终快照下测试 **516 passed / 2 ignored**（+11），46 工具冒烟 ×2、52 场景 + 22 窄宽场景、静态门禁全绿；详见 `prd/rune-migration/38-round45-verification.md`。仍保留边界：Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap/吸顶、PDF CMap/CJK、仅 Windows x64、签名/公证/NVDA/IME 外部阻塞。
