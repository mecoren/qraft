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

| 场景 | 证据（本地） | 结论 |
| --- | --- | --- |
| 欢迎页（zh） | `rune-welcome3.png` | 46 卡、4 KPI、最近使用、分类网格、224px 侧栏 |
| Markdown 编辑器 | `r19-markdown2.png` | 格式化工具条、源码高亮、右侧预览（标题/列表/表格/代码），内容顶部对齐 |
| PDF 阅读器 | `r19-pdf.png` | 打开/翻页/复制/导出、元数据条、页面列表 + 页文本 |
| Office 查看器 | `r19-office.png` | xlsx 工作表标签 + 网格、格式/大小状态、导出 |
| 关于（左导航） | `r19-about-nav.png` | 左侧竖向导航、920×640、信息/更新卡 |
| 命令面板 | `r19-palette.png` | 768×560、底部键帽 + 51 条结果 |
| 全局搜索 | `r19-search.png` | 模式左置、右上关闭、底部键帽 + 4 个结果 |
| 欢迎页（46 项） | `r19-welcome.png` | 46 KPI、Hero 图标盒、最近 3 项 |
| 工具页单卡 | `r19-base64-card.png` | 配置区 + 无边框输入/输出分栏、状态栏贴底 |
| 欢迎页（en） | `rune-en.png` | 全英文覆盖，无中文残留 |
| Base64 工具 | `rune-base64.png`、`base64-run.png` | 配置栏 + 双栏编辑器 + 执行链路 |
| 二维码 | `qr-run.png` | 输入 URL → PNG 预览 + PNG/SVG 保存 |
| 图片元数据 | `image-meta.png` | 文件选择 → 执行 → 元数据输出 |
| 设置（主题） | `rune-settings.png` | 7 套主题卡、选中态、遮罩、模态 |
| 设置（工具） | `rune-settings-tools3.png` | 收藏 + 全部工具 + 最近使用（滚动裁剪正确） |
| 关于 | `r18-about.png` | 信息页 4 页签、更新卡片（检查更新/状态/前往下载） |
| 命令面板 | `r18-palette.png` | 分组标题、48px 行（名称/描述/分类徽标）、初始无选中 |
| 全局搜索（功能） | `r18-search.png` | 「功能/文本」分段、按类别分组 |
| 全局搜索（文本） | `r18-search-text.png` | 逐行命中、行号、半透明橙黄行内高亮、替换选项 |
| 文本编辑器 | `r18-editor3.png` | 打开列表、标签条、面包屑、Rust 语法高亮、状态栏 |
| 查找替换条 | `r18-editor-find.png` | 大小写/整词/正则/替换开关、命中数、上一个/下一个、替换全部 |
| 工具卡悬停 | `r18-hover.png` | 上移 2px、光晕、图标 1.05、描边 |
| 侧栏折叠动画 | `r18-sidebar-strip.png` | 224→56 逐帧过渡（167ms） |
| 历史 | `rune-history.png` | 真实 `history.jsonl` 回读、清空确认 |
| 侧栏展开 | `sidebar-expand.png` | 分类展开、工具缩进、选中态 |

截图按仓库规则留在本地（`prd/rune-migration/evidence/*.png` 已忽略），仅提交本文字记录。

## 4. 性能（release 最终读数）

| 指标 | 目标 | 实测 |
| --- | --- | --- |
| 应用内首帧（main → 首帧） | ≤ 550 ms | **291–477 ms**（热跑 290.8 / 300.3 ms；新链接首跑 476.5 ms，含 GPU 初始化 285–467 ms，`QRAFT_RUNE_TIMING=1`） |
| 进程 → 窗口可见（Argus 口径） | Argus 同机 299 ms | **0.85–1.25 s**（848 / 925 / 1028 / 1160 / 1246 ms；排除新构建首轮 4032 ms） |
| RSS | ≤ 128 MB（Argus 同机 128.3） | Mica **133–138 MB**；`QRAFT_RUNE_OPAQUE=1` 约 131 MB |
| 空闲 CPU | ≤ 1% | **0–0.16%**（稳定轮次；新链接/Defender 扫描期间偶发 41.6% / 106.1% 尖峰，复测两轮均为 0%） |
| 46 工具 headless 冒烟 | FAIL 0 ×2 | **FAIL 0 ×2**（`every_tool_opens_and_renders` 各 1 passed / 210 filtered） |
| release 二进制 | — | **47.7 MB**（PDB 8.7 MB，未签名） |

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
