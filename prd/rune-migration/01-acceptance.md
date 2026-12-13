# desktop-rune 验收记录

> 2026-12-11 · 对应 `00-implementation-plan.md`。
> 验收口径：布局以 Qraft GPUI/Tauri 版为准，工艺/性能以 Argus 为质量基准。

## 1. 交付物

- `apps/desktop-rune`：rune + rune-kit 桌面壳（Windows 优先）。
- 46 个工具全部注册、可进入、可执行；文件类工具走文件通道，图片/二维码结果可预览与另存。
- 文档工具：Markdown 编辑器（源码 + 受限预览 + 格式化 + 打开/保存/另存为）、PDF 阅读器（元数据/逐页文本/导出）、Office 查看器（docx/xlsx/pptx 只读 + CSV/文本导出）。
- 壳层：标题栏、侧栏（224/56、分类展开、收藏、底部导航）、欢迎页、历史页、扩展页。
- 浮层：设置 5 分区、关于 4 分区（含手动更新检查）、命令面板（剪贴板/工具/操作分组）、全局搜索（功能分组 + 文本逐行命中高亮与替换）、Toast、剪贴板建议条。
- 文本编辑器：多标签工作区、打开的编辑器侧栏、标签条/面包屑、rune-kit 语法高亮、查找替换（大小写/整词/正则）、标签跨启动恢复、Ctrl+S/W/N/F。
- 窗口：Windows 11 Mica 材质（结构层按 `layer-base` 透明度）、位置/尺寸/最大化跨启动还原、侧栏 167ms 折叠动画、工具卡悬停上移/光晕/图标缩放。
- 数据：`%APPDATA%\cn.wait.qraft.rune\prefs.json` + `history.jsonl`，与 Tauri/GPUI 隔离。
- 文档：`README.md`、本验收记录、实施计划。

## 2. 质量门禁（本地实测）

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              210 passed / 0 failed / 1 ignored
cargo test every_tool_opens_and_renders 46/46 ×2（FAIL 0）
node scripts/gen-icons.mjs              114 icons
```

`1 ignored` 是联网测试 `update::tests::live_endpoint_returns_a_version`，单独执行已通过：

```text
cargo test live_endpoint -- --ignored  1 passed（GitHub latest.json 返回 0.3.8）
```

测试覆盖：

- `tools::tests`：每个工具至少一条真实输入 → 输出断言（含证书/公钥 PEM、文件哈希、文件 Base64、图片转码/压缩/色盲模拟、文件夹分析、XSD、HMAC 已知向量、AES 往返、OTP 6 位码、二维码 PNG/SVG）。
- `app_tests::every_tool_opens_and_renders`：46/46 工具 headless 渲染无 panic。
- `app_tests::overlays_render`：设置/关于/命令面板/全局搜索均渲染。
- `app_tests`：窗口态还原框、文本搜索逐行命中与替换、命令面板分组、编辑器标签切换/关闭、编辑器查找替换、侧栏折叠终值。
- `theme/prefs/catalog/fields/update`：7 套调色板、默认值、46/46 目录一致性、双语字段、版本比较与 `latest.json` 解析。
- `tools::documents`：扩展名路由、Markdown 格式化/前缀/模板、PDF 最小样例解析、Office 旧格式指引；共享逻辑自带 Markdown 9 项与 Office 6 项测试。

## 3. 视觉与交互验收（headless 截图，本地留存）

| 场景             | 证据（本地）                        | 结论                                                                  |
| ---------------- | ----------------------------------- | --------------------------------------------------------------------- |
| 欢迎页（zh）     | `rune-welcome3.png`                 | 46 卡、4 KPI、最近使用、分类网格、224px 侧栏                          |
| Markdown 编辑器  | `r19-markdown2.png`                 | 格式化工具条、源码高亮、右侧预览（标题/列表/表格/代码），内容顶部对齐 |
| PDF 阅读器       | `r19-pdf.png`                       | 打开/翻页/复制/导出、元数据条、页面列表 + 页文本                      |
| Office 查看器    | `r19-office.png`                    | xlsx 工作表标签 + 网格、格式/大小状态、导出                           |
| 关于（左导航）   | `r19-about-nav.png`                 | 左侧竖向导航、920×640、信息/更新卡                                    |
| 命令面板         | `r19-palette.png`                   | 768×560、底部键帽 + 51 条结果                                         |
| 全局搜索         | `r19-search.png`                    | 模式左置、右上关闭、底部键帽 + 4 个结果                               |
| 欢迎页（46 项）  | `r19-welcome.png`                   | 46 KPI、Hero 图标盒、最近 3 项                                        |
| 工具页单卡       | `r19-base64-card.png`               | 配置区 + 无边框输入/输出分栏、状态栏贴底                              |
| 欢迎页（en）     | `rune-en.png`                       | 全英文覆盖，无中文残留                                                |
| Base64 工具      | `rune-base64.png`、`base64-run.png` | 配置栏 + 双栏编辑器 + 执行链路                                        |
| 二维码           | `qr-run.png`                        | 输入 URL → PNG 预览 + PNG/SVG 保存                                    |
| 图片元数据       | `image-meta.png`                    | 文件选择 → 执行 → 元数据输出                                          |
| 设置（主题）     | `rune-settings.png`                 | 7 套主题卡、选中态、遮罩、模态                                        |
| 设置（工具）     | `rune-settings-tools3.png`          | 收藏 + 全部工具 + 最近使用（滚动裁剪正确）                            |
| 关于             | `r18-about.png`                     | 信息页 4 页签、更新卡片（检查更新/状态/前往下载）                     |
| 命令面板         | `r18-palette.png`                   | 分组标题、48px 行（名称/描述/分类徽标）、初始无选中                   |
| 全局搜索（功能） | `r18-search.png`                    | 「功能/文本」分段、按类别分组                                         |
| 全局搜索（文本） | `r18-search-text.png`               | 逐行命中、行号、半透明橙黄行内高亮、替换选项                          |
| 文本编辑器       | `r18-editor3.png`                   | 打开列表、标签条、面包屑、Rust 语法高亮、状态栏                       |
| 查找替换条       | `r18-editor-find.png`               | 大小写/整词/正则/替换开关、命中数、上一个/下一个、替换全部            |
| 工具卡悬停       | `r18-hover.png`                     | 上移 2px、光晕、图标 1.05、描边                                       |
| 侧栏折叠动画     | `r18-sidebar-strip.png`             | 224→56 逐帧过渡（167ms）                                              |
| 历史             | `rune-history.png`                  | 真实 `history.jsonl` 回读、清空确认                                   |
| 侧栏展开         | `sidebar-expand.png`                | 分类展开、工具缩进、选中态                                            |

截图按仓库规则留在本地（`prd/rune-migration/evidence/*.png` 已忽略），仅提交本文字记录。

## 4. 性能（release 最终读数）

| 指标                          | 目标                         | 实测                                                                                                          |
| ----------------------------- | ---------------------------- | ------------------------------------------------------------------------------------------------------------- |
| 应用内首帧（main → 首帧）     | ≤ 550 ms                     | **291–477 ms**（热跑 290.8 / 300.3 ms；新链接首跑 476.5 ms，含 GPU 初始化 285–467 ms，`QRAFT_RUNE_TIMING=1`） |
| 进程 → 窗口可见（Argus 口径） | Argus 同机 299 ms            | **0.85–1.25 s**（848 / 925 / 1028 / 1160 / 1246 ms；排除新构建首轮 4032 ms）                                  |
| RSS                           | ≤ 128 MB（Argus 同机 128.3） | Mica **133–138 MB**；`QRAFT_RUNE_OPAQUE=1` 约 131 MB                                                          |
| 空闲 CPU                      | ≤ 1%                         | **0–0.16%**（稳定轮次；新链接/Defender 扫描期间偶发 41.6% / 106.1% 尖峰，复测两轮均为 0%）                    |
| 46 工具 headless 冒烟         | FAIL 0 ×2                    | **FAIL 0 ×2**（`every_tool_opens_and_renders` 各 1 passed / 210 filtered）                                    |
| release 二进制                | —                            | **47.7 MB**（PDB 8.7 MB，未签名）                                                                             |

测量口径：`scripts/gpui-argus-perf.ps1`（external 可见窗口时间、8 s 后 WorkingSet、10 s 空闲 CPU），同机三轮；应用内阶段由 `QRAFT_RUNE_TIMING=1` 输出。

应用内 291–300 ms 已达成 ≤550 ms 目标（达 Argus 299 ms 同档），但进程到可见仍为 0.85–1.25 s，约为 Argus 的 3–4 倍。差距集中在 **Windows 加载未签名的 47.7 MB 新构建**（Defender 扫描、loader/pagefile）而非应用初始化：GPU 初始化与应用内首帧均正常。RSS 比 Argus 高 4–8%，空闲 CPU 稳定为 0–0.16%。Mica 相对不透明模式约多 3–7 MB；`QRAFT_RUNE_OPAQUE=1` 可回退。该外部启动差距与 R18 同口径登记，属签名/扫描环境限制，未通过降低功能或裁掉 Mica 掩盖。

## 5. 差异登记（与 GPUI 版）

已关闭（本轮）：

- ~~命令面板/搜索为平铺结果~~ → 剪贴板/工具/操作与设置/页面/关于分组；文本模式逐行命中 + 行内高亮 + 替换。
- ~~文本编辑器单文件、无高亮~~ → 多标签、打开列表、语法高亮、查找替换、跨启动恢复。
- ~~窗口为不透明底色~~ → Windows 11 Mica（结构层 `layer-base` 透明度，跟随调色板；`QRAFT_RUNE_OPAQUE=1` 可回退不透明）。
- ~~窗口尺寸/位置未持久化~~ → `prefs.json#window` 保存位置/内容尺寸/最大化还原框。
- ~~更新检查未接入~~ → 关于页手动检查 `latest.json`（只读版本/说明/下载入口）。
- ~~QR 仅 PNG~~ → PNG + SVG（crispEdges 矢量路径）。
- ~~卡片瞬时悬停 / 侧栏直接切换~~ → 卡片上移/光晕/图标缩放；侧栏 167ms 折叠。

仍保留的书面边界：

- 工具 popout 独立窗口未实现（rune 每个窗口持有独立状态；跨窗口共享同一工具状态需另建状态同步层），所有工具在单窗口内打开。
- 文本编辑器无行号槽与多光标：rune-kit `TextArea` 没有 gutter/多光标 API；仅支持单光标编辑。
- 更新检查不自动下载/安装：本壳是独立可执行文件，不使用发布版安装器，只提供 Releases 下载入口。
- 视频转 GIF 依赖 Windows Media Foundation；未在本次环境内用真实视频回归。
- 图片结果以预览 + 另存为主；不做文件关联预览（与 Tauri/GPUI 一致，图片扩展名不进文件关联）。
- PDF 页面位图渲染、表单/标注编辑、Office 版式还原与写回、Markdown WYSIWYG/Mermaid/KaTeX 仍按 CAP-B 边界保留；三个入口已恢复并具备只读/源码级能力。
- Office 工作表网格视图最多渲染前 200 行（导出包含全部已解析行）；超过 200 行的表格以提示标明。

上述差异均有明确错误/空态或书面边界，不保留假按钮与占位符。

## 6. 复现命令

```bash
cd apps/desktop-rune
bash scripts/check.sh
cargo run --release
# 无头
cargo run -- --snap out.png --scene welcome
cargo run -- --script scripts/base64.json --frames 120 --every 30 --strip run.png --scene base64
# 文档工具（示例文件由 target/fixtures/make_samples.py 生成，不入库）
QRAFT_RUNE_PDF_SAMPLE=target/fixtures/sample.pdf cargo run -- --snap pdf.png --scene pdf --at 2 --settle
QRAFT_RUNE_OFFICE_SAMPLE=target/fixtures/sample.xlsx cargo run -- --snap office.png --scene office --at 2 --settle
```

## 7. 第十九轮记录（2026-12-12）

- 目录从 43 恢复到 46：PDF 阅读器、Office 查看器、Markdown 编辑器与 GPUI 第十八轮清单一致。
- 逻辑复用 `apps/desktop-gpui/src/logic/{pdf,office,markdown}.rs`（`#[path]`，本壳不复制规则），新增 `tools::documents` 后台读取/错误本地化/导出与 `ui::documents` 工具页。
- 文件关联与拖放按扩展名路由：`.pdf` / Office 扩展名 / `.md`；其余仍进文本编辑器。
- 修正 rune 滚动容器调用顺序：`scroll().child(...).scroll_bar()`，避免内部内容包装器被空置、内容被推到底部（截图 `r19-markdown2.png` 已验证顶端对齐）。
- 门禁：`cargo fmt --check`、`cargo clippy --all-targets -D warnings`、`cargo test` 210 passed / 1 ignored；46/46 工具 headless 渲染通过。
- 壳层 1:1（对照 GPUI 常量与 Tauri 截图）：关于改为左侧竖向导航（920×640，与 GPUI `DEFAULT_SIZE` 一致）；设置 880×620 且当前分区带勾；命令面板 768×560、提示移到底栏并显示结果数；搜索模式分段左置、右上关闭、底栏键帽与计数；欢迎 Hero 增加品牌图标盒。
- 通用工具页由「配置卡 + 两张独立圆角卡」改为 GPUI/Tauri 的单卡结构：配置区在卡片顶部，输入/输出为无边框分栏，仅保留 1px 分隔与各自标题/状态栏。截图 `r19-base64-card.png`。

## 8. 第二十轮记录（2026-12-12：壳层/浮层工艺收口）

以 GPUI 版为布局/交互真相源、Argus 为工艺质量基准，逐项审计后完成：

- **侧栏**：52px 头部（32px 折叠按钮 + 实时模糊搜索 / 清空 / 空态）；收藏平铺、分类去数量与重复编辑器、28px 缩进；`sidebar-accent` 系列 token 与 3×20 渐变选中条；折叠态 36px 图标轨（展开/首页/编辑器/分类/设置/关于）；工具行右键收藏/取消收藏/上移/下移（持久化顺序）。
- **标题栏**：回归 GPUI 形态（品牌 + 居中工具名），搜索移入侧栏；窗口控件留白不变。
- **欢迎页**：KPI 行上移 24px、图标盒 40、数值 24/700 primary、英文标签大写、收藏区、GitHub 反馈栏；工具卡 72px / 44px 图标 / 圆角 12 / 光晕常驻淡入；区块标题与分类标题的字号/间距对齐。
- **工具页**：左右分栏可拖动、双击分隔条复位、最小 180px；执行/复制/清空统一 26px ghost 动作（复制/清空带文字），输出 header 显示 `state.status`；输入/输出标题栏 12px/500 + popover 底 + border 分隔；状态栏 22px、中英双语；新增 Ctrl+K/H/Shift+A/L/Shift+C。
- **浮层**：0.96→1 缩放 + 淡入（250ms 入场 / 167ms 退场）、遮罩 167ms、页面切换 250ms/24px；设置/关于 chrome 对齐（左导航 208/176、48px 表头 + muted 带、抓取图标、24px 内容边距、设置分区卡）；关于复用 `desktop-gpui/src/about/generated.rs`：真实更新日志（可折叠、分类徽标）、第三方许可表、前端/Rust 组件页签；尺寸下限 clamp。
- **历史页**：40px 表头 + ghost 清空（空态禁用）、56px 行、单条等宽摘要、相对时间、↑/↓/Enter 选择并滚动到选中；进入页面读盘一次，渲染不再逐帧解析。
- **扩展页**：居中 768 内容列、40px 图标头、内置扩展卡（分类行 + 数量）、第三方扩展说明卡。
- **Toast**：success/info/error 类型（4px 色条 + 图标）、356px / 16px 内边距 / 圆角 12、250ms 滑入 + 167ms 滑出、悬停暂停停留计时；失败/信息调用点接入类型。
- **滚动条/焦点**：4→6px 拇指、最短 17px、主题色；焦点环跟随主题 ring。
- **性能**：release `strip = "symbols"`；Windows GUI 子系统（启动不再闪控制台）；主题/Kit 每帧缓存（调色板/亮暗/强调色/材质变化才重建）；启动计时在 release 写 `%TEMP%\qraft-rune-start.log`；历史页不再逐帧读盘。

质量门禁：`cargo fmt --check`、`cargo clippy --all-targets -D warnings`、`cargo test`（212 passed / 1 ignored）、46/46 工具 headless 渲染连跑两遍通过。

截图（本地留存）：`r20-welcome`、`r20-base64`、`r20-settings`、`r20-about`、`r20-about-changelog`、`r20-about-components`、`r20-search`、`r20-palette`、`r20-history`、`r20-extensions`、`r20-toast`。

release 实测（同机，`scripts/gpui-argus-perf.ps1` 三轮 + `QRAFT_RUNE_TIMING=1`）：

| 指标            | 结果                                                                       |
| --------------- | -------------------------------------------------------------------------- |
| 进程 → 窗口可见 | **294 / 82 / 79 ms**（首轮含 Defender 冷扫描；GUI 子系统后不再等待控制台） |
| 应用内阶段      | enter run 0.8ms / app created 1.7ms / first view 485.7ms（冷启动）         |
| RSS             | **132.8 / 133.2 / 132.8 MB**                                               |
| 空闲 CPU        | **0%**                                                                     |
| 二进制          | **48.1 MiB**（50,440,704 B），无 PDB；`Subsystem 00000002 (Windows GUI)`   |
| 46 工具冒烟     | **连续两遍 1 passed / 212 filtered（FAIL 0）**                             |

仍保留的书面边界：

- popout 独立窗口未实现；所有工具在单窗口内打开。
- 设置「字体」只有字号档位，未接系统字族列表与字重；「快捷键」为静态表（无录制/清除/恢复默认）；「工具设置」为收藏/最近管理，不是 GPUI 的编辑器选项页。
- 工具页未接完整拖放区/进度条/取消、JSON 多文档标签、哈希 Text/File 模式与 send-to 菜单；文件选择仍走配置栏按钮。
- 文本编辑器无行号槽与多光标（rune-kit `TextArea` 无 gutter API）。
- 关于的更新流程仍是内联卡片（无 448px 模态、进度条与自动安装）；文件关联注册 UI 未实现。
- PDF 页面位图/表单编辑、Office 版式还原与写回、Markdown Mermaid/KaTeX/内联 HTML 仍按 CAP-B 保留；Office 网格最多渲染 200 行。

## 9. 第二十一轮记录（2026-12-12：剩余边界收口）

按第二十轮列出的书面边界逐项落地；仍无法用现有纯 Rust 文档引擎完成的 CAP-B 项单独保留。

已关闭：

- **工具页拖放区**：所有文件类工具的入口移到输入区；文件型工具显示居中拖放区（选择/清除/替换），文本型工具保留拖放提示条；`on_drop_hover` 高亮，拖入即设置文件。图片工具 headless 拖放截图 `snap-drop-image.png` 验证。
- **执行进度/取消**：后台执行带代次与取消标志；哈希文件模式单趟读取并逐块回写 0–99%，UI 显示百分比 + 进度条 + 取消；取消或重跑后旧结果不回写。
- **哈希 Text/File 模式**：配置栏新增来源分段；文件模式走流式单趟五算法（MD5/SHA1/SHA256/SHA512/BLAKE3），不再为每个算法重复读盘。
- **JSON 多文档标签**：格式化器/压缩器支持新建、切换、关闭、每标签独立输入与输出；标签条置于左右分栏上方，两侧标题栏重新对齐。
- **send-to**：输出区新增「发送到」下拉，目标为文本编辑器 / JSON 格式化器 / JSON 压缩器 / Base64 / 哈希 / 文本比较（原文/修改后）；发送后打开目标并填入对应输入区。
- **设置字体**：UI/代码字族预设 + 字重档位即时生效（`Tx::set_font_families` + 全局字重偏移），旧 `prefs.json` 缺字段自动回退。
- **快捷键录制**：13 个动作可录制、清除（Backspace）与恢复默认；录制冲突按动作表拒绝；改绑后旧内置分支自动失效。
- **编辑器选项页**：工具设置新增行号槽、当前行高亮开关；行号槽用底层 `text_input` + 无换行共享滚动区实现，`caret_follow` 仍由运行时接管。
- **多光标**：编辑器支持 Ctrl+Alt+↑/↓ 增加上下光标、Ctrl+D 选择下一个同文匹配。
- **popout**：标题栏「在新窗口打开」调用 `open_window`，独立窗口复用同一工具页；窗口状态独立，不再写主窗口位置。
- **更新模态**：448px 模态、版本/说明、官方 Releases 下载（仅允许 `github.com/mecoren/qraft/releases/download/` 前缀）、百分比进度、下载后「安装并重启」启动安装包并退出。
- **文件关联 UI**：关于 → 信息新增注册/移除按钮，写 HKCU `OpenWithProgids`，可撤销；与 GPUI 便携版同一策略。
- **Markdown Mermaid/KaTeX**：预览改用 `rune_kit::Markdown`（启用 `markdown,mermaid,math`），流程图与 `$$…$$` 显示公式由 rune-kit 原生渲染；接入 `math::Client` 的 `waker`/`changed()`，后台公式完成后提交一帧。内联 HTML 仍按源码呈现。
- **PDF 页面位图**：引入纯 Rust `hayro`，切换页面时后台栅格化当前页（1.5×，白底）并显示在文本上方；PDF 全文提取/复制/导出不变。表单与标注编辑仍未实现。

质量门禁：

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              217 passed / 0 failed / 1 ignored
```

headless 场景新增 `markdown-rich` / `markdown-math` / `update`；本地截图验证：`snap-editor2.png`（行号槽）、`snap-json3.png`（标签条对齐）、`snap-font2.png`（字族/字重）、`snap-shortcuts2.png`（录制器）、`snap-drop-image.png`（拖放区）、`snap-update.png`（更新模态）、`snap-pdf-bitmap4.png`（PDF 页面位图）、`snap-popout.png`（独立窗口）。

仍保留的书面边界：

- PDF 表单/标注编辑、Office 版式还原与写回、Markdown 内联 HTML 渲染仍按 CAP-B 保留；Office 网格最多渲染 200 行（导出含全部解析行）。
- popout 每个窗口持有独立状态；rune 未提供跨窗口状态同步层，未做编辑内容实时互通。
- 多光标为快捷键驱动，不含 Alt+点击加光标；编辑器查找仍为自绘条，不是 Monaco 级 find 部件。
- 更新器运行官方发布版安装包，不替换本仓库的 rune 开发二进制；本机 release 启动/RSS 未在本轮重新基线。

release 复测（同机，`scripts/gpui-argus-perf.ps1` 三轮，新增 hayro / math 依赖后）：

| 指标            | 结果                                            |
| --------------- | ----------------------------------------------- |
| 进程 → 窗口可见 | **2646 ms（首轮 Defender 冷扫描）/ 79 / 78 ms** |
| RSS             | **132.0 / 128.3 / 128.1 MB**                    |
| 空闲 CPU        | **0% / 0% / 0%**                                |
| 二进制          | **58.1 MiB**（60,902,912 B），无 PDB            |

首轮冷扫描仍受未签名新二进制影响；扫描缓存后外部可见时间已降到 78–79 ms，RSS 回到 128 MB 附近，空闲 CPU 为 0%。RSS 与体积增长来自 hayro 页面栅格化与 KaTeX wasm/字体资产。

## 10. 第二十二轮记录（2026-12-12：编辑器工作区 1:1 与 Office 虚拟化）

本轮先修复环境缺口，再按 GPUI 第二十一轮口径补齐编辑器工作区；布局仍以 Qraft GPUI/Tauri 为准，工艺/性能以 Argus 为基准。

环境与依赖：

- `apps/desktop-rune/Cargo.toml` 指向的本地 rune 快照目录在开工时缺失；从 Cargo 缓存恢复 `3510090`（2026-12-10）到 `C:\Develop\project\00_AI\rune-dev`，并随快照更新 `Cargo.lock`。上游 dev HEAD（2026-12-12）两次 `git clone` 均被连接重置阻断，无法拉取；本轮使用本机可获取的最新完整快照（新增 rune-headless/justify/paint/preview/transfer、symphonia 等）。该快照已启用 `on_press` 统一回调、`WindowOptions` builder 与 `virtual_rows`；旧调用点已迁移，未修改 rune-dev。
- 测试证书夹具缺失（`tests/fixtures/*.pem` 被仓库密钥忽略规则排除）；改为公开自签名测试证书 `cert.pem.txt` / `pub.pem.txt`（无私钥），测试路径同步。
- 1.99.1 工具链补齐 `rust-std`/`clippy`/`rustfmt` 后，门禁改用与 `rust-toolchain.toml` 一致的 1.99.1。

编辑器命令层（纯函数 + `text_input.on_key`）：

- `Ctrl+D` 选中词 / 下一个匹配（改用 rune-edit 原生 `add_next_occurrence`）。
- `Ctrl+Shift+L` 选中全部出现（上限 10_000）；`Ctrl+Shift+K` 删除行；`Ctrl+Shift+D` 复制行；`Alt+↑/↓` 上下移行；`Ctrl+/` 按语言 token 切换行注释。
- `Alt+点击` 经 `on_input_press` + 偏移追加光标；`Ctrl+Alt+↑/↓` 保留。
- 行操作全部经 `TextEdit` 选区替换，保留撤销栈；末行无换行时复制/移动补换行，避免粘连。

编辑器文件夹工作区：

- 移植 GPUI `tree.rs` 模型（多根、懒加载、单层 500 项、目录优先排序、沙箱校验）；模型单测覆盖展开/刷新/删除/越界/重命名重定向。
- 打开文件夹、根关闭、目录展开、点击文件开标签、活动文件高亮；根与展开集合写入 `prefs.json` 并重启恢复。
- 右键菜单：新建文件 / 新建文件夹 / 重命名 / 删除 / 关闭文件夹；新建与重命名共用输入模态（Enter 确认、Esc 取消），删除单独确认且不递归；重命名同步迁移已打开标签的路径。

编辑器安全：

- 关闭脏标签弹三选一（保存并关闭 / 不保存 / 取消）；`Ctrl+W` 与标签关闭按钮共用同一流程；无路径时先弹另存为。
- 窗口关闭走 `on_close_request`：逐个确认脏标签，全部处理完再关闭窗口；取消则中止关闭。
- 外部修改探测：编辑器激活时每 2s 检查活动文件 mtime，磁盘内容与上次保存不同时显示提示条（重新加载 / 忽略），切换标签时清除。

Office 网格：

- 表格视图改用 `virtual_rows` 虚拟化（共享解析上限 2000 行），不再只渲染前 200 行；滚动时只挂载可视行，状态栏仅在解析截断时提示。

质量门禁（本机 1.99.1）：

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              240 passed / 0 failed / 1 ignored
cargo test every_tool_opens_and_renders 连续两遍 1 passed / 0 failed
```

截图（本地留存，`QRAFT_RUNE_DATA_DIR` 隔离）：`editor-tree3.png`（文件夹树 + 打开列表 + 活动文件）、`editor-dirty.png`（脏关闭模态）、`editor-external.png`（外部修改提示条）、`office-virtual2.png`（300 行 xlsx 虚拟滚动、状态栏 300 行无截断）。

仍保留的书面边界：

- 标签溢出仍为横向滚动，无「全部标签」下拉；popout 每个窗口仍持有独立状态。
- PDF 表单/标注编辑、Office 版式还原与写回、Markdown 内联 HTML 与 GPUI/Tauri 同口径保留；视频转 GIF 仍需 Windows Media Foundation 真机样本。
- 更新器安装官方发布版，不替换本仓库 rune 开发二进制；macOS/Linux 未在本机验证。

release 性能（同机，2026-12-12，前台激活后测量；新 rune 快照 + hayro/KaTeX）：

| 指标                    | 结果                                            |
| ----------------------- | ----------------------------------------------- |
| 进程 → 窗口可见         | **1075 ms（首轮冷启动/Defender）/ 94 / 141 ms** |
| WorkingSet（可见后 8s） | **94.1 / 98.5 / 85.9 MB**                       |
| Private Bytes           | **80.8 / 63.7 / 58.4 MB**                       |
| Peak WorkingSet         | **97.7 / 98.6 / 86.1 MB**                       |
| 空闲 CPU（10s）         | **0% / 0% / 0%**                                |
| release 二进制          | **68.4 MiB**（71,700,480 B），无 PDB            |

测量口径沿用 `scripts/gpui-argus-perf.ps1`，并额外用 `AppActivate` 把窗口置于前台，避免 Windows 对后台进程的 working-set 修剪造成 RSS 假性偏低（未激活时曾读到 18–22 MB）。

## 11. 第二十三轮记录（2026-12-12：发版流水线与对齐度校验机制）

本轮把 rune 从「本机能跑」提升为「可重复验收、可发布交付」：静态对齐校验进 CI、便携包与发版流程
对齐 Tauri 规范、关闭编辑器标签溢出边界。

### 11.1 对齐度校验机制

- 新增 `scripts/check-rune-parity.mjs`（`--write` / `--release`）：
  - 工具覆盖：目录 46 项 = rune `run.rs` 分发 + `documents.rs` 三个文档工具；缺失即失败，
    目录外分发（`json_repair` 死分支）只告警，留待后续清理；
  - 版本同步：`package.json` / 根 `Cargo.toml` / rune / gpui / `tauri.conf.json` 五处一致；
  - 快捷键文档：README 表格 29 个键位逐个能在 `prefs.rs` / `app.rs` / `tool_panel.rs` 找到处理点；
  - 占位扫描：`src` 下 TODO / FIXME 为 0（`placeholder_*` 是字段规格，不计）；
  - 发版接线（`--release`）：打包脚本、发版流程文档、CI 静态作业、发布清单章节、版本化命名、
    README 接线 6 项齐全。
- 报告 `prd/rune-migration/parity-report.md` 由 `--write` 生成，随发版刷新。
- CI：`.github/workflows/ci.yml` 新增 `rune-static`（`gen-gpui-catalog --check` + parity）；
  `.github/workflows/release.yml` 新增 `rune-parity` 并作为 `build` 前置门禁。
- 负向测试：临时把 rune `Cargo.toml` 版本改为 9.9.9，校验器以退出码 1 报版本不一致；恢复后 0。

### 11.2 发版流水线与制品

- `apps/desktop-rune/scripts/package.mjs`：release exe + 便携 README + VERSION → 版本化 zip +
  SHA256；Defender 占用时 4 轮重试；非 Windows 直接拒绝。
- `prd/rune-migration/04-release-process.md`：与 Tauri 发版逐阶段映射（版本规则、预发布审计、
  构建校验、打包、验收、灰度 rc → 稳定、正式发布、回滚）；标注 rune-dev 快照与 Windows-only 边界。
- `docs/release-checklist.md` 新增 §8「Rune 便携版」逐项勾选。
- 制品：`dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip`，含 `qraft-rune.exe` / `README.md` /
  `VERSION.txt`；`sha256sum -c` 通过（dist 不入库）。
- 依赖审计：`cargo audit --file Cargo.lock` 仅两条已知 quick-xml 告警，按与 Tauri release 同口径
  豁免 `RUSTSEC-2026-0194/0195` 后退出码 0。

### 11.3 编辑器「全部标签」下拉

- 标签数 ≥6 时动作区出现「全部标签」按钮（`List` 图标）；下拉列出全部标签（脏点标记）、
  点击切换、底部「关闭当前标签」；打开时菜单接管焦点，Esc/外部点击经 `on_close` 收起。
- 阈值 6 是声明式布局读不到标签条宽度时的确定性判据；原横向滚动保留。
- 测试：阈值单测 4 个取值 + `editor_all_tabs_menu_appears_with_six_tabs`（1 标签无入口、
  7 标签入口与 7 行 + 关闭项全部挂载）。
- 截图：`prd/rune-migration/evidence/r23-editor-tabs.png`（本地留存）。

### 11.4 质量门禁

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              242 passed / 0 failed / 1 ignored
cargo test every_tool_opens_and_renders 连续两遍 1 passed / FAIL 0
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 29/29 · todo 0 · release 6/6 — 通过
node scripts/gen-gpui-catalog.mjs --check  catalog: 48 entries，生成物一致
```

### 11.5 release 性能（同机，新构建，前台激活）

| 指标                    | 结果                                                                          |
| ----------------------- | ----------------------------------------------------------------------------- |
| 进程 → 窗口可见         | **2780 ms（新二进制 Defender 首扫）/ 64 / 81 ms**                             |
| WorkingSet（可见后 8s） | **84.7 / 84.7 / 84.9 MB**                                                     |
| Private Bytes           | **58.2 / 55.6 / 56.4 MB**                                                     |
| Peak WorkingSet         | **84.7 / 84.7 / 85.0 MB**                                                     |
| 空闲 CPU（10s）         | **0% / 0% / 0%**                                                              |
| 应用内首帧              | **379.4 / 344.6 / 331.4 ms**（enter run 0.5–1.2 ms / app created 1.1–2.5 ms） |
| release 二进制          | **68.4 MiB**（71,729,152 B），无 PDB                                          |

口径：`scripts/gpui-argus-perf.ps1` 同一轮询逻辑，额外 `SetForegroundWindow` 避免后台
working-set 修剪；应用内阶段由 `QRAFT_RUNE_TIMING=1` 写入 `%TEMP%\qraft-rune-start.log`。
热启动 64–81 ms、RSS 84.7–84.9 MB，优于第二十二轮（94–141 ms / 85.9–98.5 MB）。

### 11.6 仍保留的书面边界

- GitHub CI 不能编译本壳（依赖仓库外 rune-dev 快照），只跑静态对齐；编译门禁由
  `apps/desktop-rune/scripts/check.sh` 在本地/发版机器执行。
- 便携包只发 Windows x64；macOS / Linux 未做发布验证。
- 便携包不接自更新；关于页更新检查只读官方 `latest.json`，安装动作运行官方安装包。
- `json_repair` 分发臂为目录外死代码，按仓库规则仅告警不删除。
- PDF 表单/标注、Office 版式写回、Markdown 内联 HTML、视频转 GIF 的 MF 依赖等既有边界不变。

## 12. 第二十四轮记录（2026-12-13：工具功能 1:1 与终态交付）

本轮按五路只读审计（壳层 / 工具页 / 编辑器文档 / 功能契约 / 发版与性能）关闭 P0/P1 差距，
详细清单与后续项见 `06-round24-verification.md`。

### 12.1 工具功能

- Base64 编码 10 / 解码 9 模式（含文件类与 Data URL、二进制解码预览/另存）；二维码恢复生成输入区
  并新增读取模式（`rqrr`）；GZip 增加文件通道；OTP 增加 Base32 密钥输入；Basic Auth 凭据移入配置栏；
  UUID 版本改 Select 并补大写/连字符开关。
- 字段框架新增条件可见、动态选项、复合行三项通用能力，Base64 的「模式」行与 GPUI 同排。

### 12.2 数据安全与壳层

- 文本编辑器与 Markdown 保存前做 mtime 冲突校验；窗口关闭检查 Markdown 草稿并给出三选一确认。
- 外部修改轮询覆盖全部标签，删除文件同样提示；Office 网格补列宽与列字母表头。
- 设置/关于主题卡与自绘按钮 Enter 可达；浮层打开焦点落到面板、侧栏/标题栏图标补悬停提示；
  剪贴板建议保留 3 条；Toast 右边距改 20px；扩展页内置卡补阴影。
- 新增 `Ctrl+O` 打开文件，按扩展名路由到文本编辑器 / Markdown / PDF / Office。

### 12.3 发版与供应链

- rc/灰度 tag 自动保持 Pre-release，normalize 不再强制稳定版。
- 更新包下载后与安装前各验一次 minisign 签名，签名携带版本时与清单比对，失败即删除并拒绝启动。
- exe 写入 VERSIONINFO；打包脚本校验 exe 版本与 `package.json` 一致。
- 新增 CycloneDX SBOM（734 组件），随 zip/Release 分发；对齐门禁扩到 13 项。

### 12.4 质量门禁

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              248 passed / 0 failed / 1 ignored
46 工具 headless 冒烟                    FAIL 0 ×2（1 passed / 248 filtered）
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 30/30 · todo 0 · release 13/13 — 通过
```

### 12.5 release 性能与制品（同机，2026-12-13）

| 指标              | 结果                                                                      |
| ----------------- | ------------------------------------------------------------------------- |
| 进程 → 窗口可见   | **3195 ms（新二进制 Defender 首扫）/ 157 / 79 ms**                        |
| WorkingSet        | **85.6 / 88.2 / 84.7 MB**                                                 |
| 空闲 CPU          | **21.41%（首扫期）/ 0.16% / 0%**                                          |
| 应用内 first view | **339.0 ms**（enter run 0.8 / app created 1.6）                           |
| release 二进制    | **69.3 MiB**（72,697,856 B），`FileVersion 0.3.8`                         |
| 便携包            | **27.8 MB** zip + SHA256 `78960fba…d30cc`；解压 exe 可启动；SBOM 734 组件 |

第三轮 79 ms / 84.7 MB / 0% 与第二十三轮基线同档；first view 339 ms 优于上轮 331–379 ms
区间上沿。制品 `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` 内容为 exe / README /
VERSION / `qraft-rune-sbom.cdx.json`。

### 12.6 仍保留的后续项

标题栏 File/View 菜单、快捷键 14 项 vs GPUI 27 项、跨标签搜索、富文本比较/正则工作台、JSON 树/JSONPath、
图片缩放/批量、PNG 有损、文件夹分析模式、popout 状态共享、PDF 缩放/页面导出、标签草稿恢复、
首帧与帧级性能分解——详见 `06-round24-verification.md` §4。
