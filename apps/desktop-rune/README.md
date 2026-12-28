# desktop-rune

Qraft 桌面版，使用 [Rune](https://github.com/anomalyco/rune) + rune-kit 实现：原生渲染、无 WebView、无遥测、无账号。

## 功能

- **46 个工具**：Base64（编码 10 / 解码 9 模式，含文件/图片/音频/视频/PDF 与 Data URL；音视频解码结果可另存文件（不做内嵌播放），PDF 解码提供首页位图预览）、GZip（文本 + 文件通道）、HTML、JWT（含 `iat`/`nbf`/`exp` 有效期状态与本地时间）、Basic Auth、证书/公钥解码（PEM / 原始 DER / HEX DER / Base64 DER；公钥解析支持 SPKI 与 PKCS#8 / PKCS#1 / SEC1 私钥元数据，不回显私钥材料）、正则、XML/XSD、JSON 格式化/压缩/修复/实体类生成（TS/Java/Go/Rust/Python/C#）、SQL/XML/YAML/TOML、哈希、Lorem、密码（易混淆字符开关）、二维码（默认图片读取，生成 + 读取；拖入/粘贴图片自动切到读取并识别）、UUID/ULID/NanoID（自定义字母表）、HMAC（SHA-1/224/256/384/512，hex/base64/base64url）、OTP（TOTP/HOTP，含校验码校验）、AES、色盲模拟、图片转换（目标格式 / 质量 / 百分比缩放与精确宽高 / 背景扁平化）/ PNG 压缩 / 图片元数据（含源图预览）、视频转 GIF、文本处理（转义/URL/Unicode/大小写/行操作/词频/行编号/查找提取/统计）、文本比较（多文档标签 + 交换两侧 + 工作区持久化 + 并排/行内视图切换 + 隐藏未变更行 + 行内差异高亮 + 相似度）、列表比较、重复检测（按行/子串 + 保留策略 + 值/数量结果表与统计/TSV 导出）、文件夹分析（扫描结构化报告 / 搜索按文件分组 / 单文件结构化解析）、文本编辑器、Markdown 编辑器、PDF 阅读器、Office 查看器、Cron（常用预设 + 自然语言描述）、IPv4 子网、JSON↔CSV、IP 解析（离线 CIDR + 可选 ip-api.com 归属地）、时间戳（时间戳 / 日期串 / `now` / ISO 8601 自动识别与量级判定）、进制（2–36 与位宽）、JSON 数组表格（可按列升/降序并输出 Markdown / CSV / TSV）、颜色转换（默认自动识别输入格式）。
- **文档阅读**：PDF **多文档标签**（同路径复用刷新、切换保留每标签页/缩放/表单/标注态、脏关闭确认、合并全部标签、按范围提取到新标签、Ctrl+Tab/Ctrl+Shift+Tab 切换、中键关闭、自动滚入可视区）、元数据/页面位图（单页与连续页，连续页只渲染可视窗口附近的页）/逐页文本与全文导出、**跨页全文搜索（命中列表/点击跳页）**、连续页滚动同步当前页、25% 缩放步进（50%–300%）与四档快捷缩放、**表单填写保存**（文本/复选/单选/下拉/选项列表/按钮/签名域只读；与 GPUI 共用 `pdf_form.rs`）、**高亮/删除线/便签/文本标注写入**、**提取本页 / 合并多份 PDF**；Office（docx/xlsx/pptx）查看与**多文档标签**（同路径复用刷新、每标签保存工作表/幻灯片/Word 编辑态与单元格编辑矩阵、Ctrl+Tab/Ctrl+Shift+Tab 切换、中键或关闭按钮后激活相邻标签）、**Word 段落编辑并另存 DOCX**（未编辑导出时原样保留原 DOCX；阅读视图含块/标题/表格统计与标题大纲定位）、**幻灯片列表摘要 + 画布 + 前后翻页**、**工作表单元格编辑/导出（2000 行 × 100 列上限，截断表只读；行号列、横向滚动与粘性表头）**、docx/xlsx 内容导出、CSV/文本导出；Markdown **多文档工作区**（标签新建/切换/固定置顶/重命名/中键与 × 关闭/脏关闭三选确认；标签、内容、激活项与视图/主题/大纲偏好持久化到本壳 `prefs.json#markdownWorkspace`，首次使用注入示例文档）、源码/分屏/预览/**富文本（标题/引用/列表/任务/代码/分隔线/公式/图片/表格/HTML 块所见即所得）** 四视图、五套预览主题（Qraft/GitHub/Newsprint/Pixyll/Night）、**预览内容宽度窄栏/自适应切换**（持久化到 `markdownWorkspace.contentWidth`）、可折叠大纲导航（点击定位源码行）、统一状态栏（行列或当前章节、选区统计、字数/行数/阅读时间、编码与大小）、源码 `CodeEditor` 语法高亮与滚动、rune-kit 预览（Mermaid 图表、KaTeX 公式、白名单内联 HTML 转换、front matter 属性表、GitHub alerts、任务清单点击回写、外链/`mailto:` 打开、`=WxH` 图片尺寸、代码块语言行与复制按钮）、**本地图片内联渲染与点击灯箱**（相对/绝对/`file://`/`mdasset:` 路径，灯箱缩放/平移/适应窗口、Esc 或遮罩关闭，右键保存/复制图片；剪贴板粘贴与拖入图片写入数据目录 `markdown-assets/` 并插入 `mdasset:` 引用；按探测编码打开并原编码保存（UTF-16 BOM / GB18030 等）；远程图片按本地优先不联网，仅显示 alt 文本）、复制源码/富文本/HTML 源码、打开/保存/另存为/导出独立 HTML、`Ctrl+N`/`Ctrl+W`/`Ctrl+Tab` 标签切换与 `Ctrl+Shift+S` 全部保存、**源码查找/替换条**（Aa / 整词 / 正则 / 替换开关、计数与上一个/下一个、全部替换、`$1` 捕获组、匹配底色高亮；`Ctrl+F` 打开，预览保留并在预览内高亮命中、富文本自动切到分屏）、**外部修改 2s 轮询与保存冲突处理**（标签警示图标、外部修改条「重新载入 / 保留本地」、保存冲突条「覆盖保存 / 重新载入 / 取消」，覆盖后继续保存并关闭流程）。
- **壳层**：32px 自绘标题栏（文本/Markdown 编辑器上下文提供「文件 / 视图」菜单，可 popout 到独立窗口；popout 打开时继承当前工具内容、关闭时把结果回写主窗口，窗口位置独立持久化）、224/56px 侧栏（52px 头部：折叠 + 实时搜索；折叠态 36px 图标轨；分类行工具计数与分组发丝线；当前导航/历史/打开的编辑器左侧 2px 强调指示；工具行右键「在新窗口打开」/收藏/上移/下移）、欢迎页 KPI/最近/收藏/分类网格 + 命令面板/全局搜索快捷动作 + 反馈栏、历史页键盘选择、输出摘要/耗时展示与右键菜单（复制输入/输出/打开工具）、扩展页内置/第三方说明。
- **浮层**：设置（7 档主题：System / 黑曜石 / 深海 / 暮光 / 翡翠夜 / 日光 / 自定义，Custom 支持 `#RRGGBB` 与 12 个预设色块；本机系统字体枚举 + 界面/代码字族；5 档字号 0.875×–1.375× 与 5 档字重；通用（含历史最大条数 0–10000 与清空前确认）/ 工具 / 27 项快捷键录制 / 从 Tauri·GPUI 只读导入收藏与最近使用 / 偏好导出与导入 JSON 备份）、关于（信息/真实更新日志/许可表/核心组件与 Rust 依赖清单，含手动更新检查、下载进度与安装、文件关联；更新日志卡片支持键盘展开）、命令面板（Ctrl+P，剪贴板/工具/操作分组，匹配高亮与选中指示条）、全局搜索（Ctrl+Shift+F，默认文本模式：全部打开标签的逐行命中高亮/分页/按文件替换/跨标签替换，正则替换支持 `$1`/`${name}` 捕获组；可切到功能模式索引工具/配置字段/设置/页面；工具配置字段与设置字段命中可滚动到对应锚点）；浮层 0.96→1 缩放入场、页面 24px 位移转场；全局快捷键过滤按键连发，更新下载/安装期间禁止误关模态；侧栏/标签/主题卡补齐 current/expanded/selected/pressed 语义与输入标签。
- **文本编辑器**：多标签工作区、打开的编辑器 + 文件夹树侧栏（打开文件夹、树内新建/重命名/删除、根与展开状态持久化）、行号槽、当前行高亮、括号配对高亮、按缩进折叠（行号槽箭头 + `Ctrl+Shift+[` / `Ctrl+Shift+]` 折叠/展开当前块，视图菜单折叠/展开全部）、多光标（Alt+点击、Ctrl+Alt+↑/↓、Ctrl+D、Ctrl+Shift+L）、行操作（Ctrl+Shift+K/D、Alt+↑/↓、Ctrl+/ 注释）、语法高亮、**状态栏文件编码（UTF-8/BOM、GB18030、Big5、Shift-JIS、EUC-KR、Windows-1252、UTF-16 LE/BE，支持按编码重新打开与保存）、LF/CRLF 行尾、缩进（空格/Tab、宽度、检测/转换/裁剪行尾空白）、语言模式**、`.md` 标签「编辑 / 分屏 / 预览」三态视图（按标签记忆）、诊断行弱底与行号槽标记（诊断徽标点击跳转首条）、右键菜单「切换字符命名风格 / 切换大小写」、每标签自动换行（视图菜单）、`Ctrl+点击` 打开 URL / `mailto:` 邮箱链接、`.mdx` 路由、自动换行、查找/替换（大小写/整词/正则）、**超过 20MB 的文件进入只读大文件视图**（后台行索引 + 锚点式行窗口 + 虚拟滚动、流式搜索与命中跳转、转到行、复制当前行、关闭取消；不整读进内存、不参与保存与草稿）、外部修改提示（全标签轮询 + 删除提示）、保存前 mtime 冲突拦截、脏关闭确认（标签/窗口/Markdown 草稿）、标签跨启动恢复、标签固定/全部保存/关闭其他/关闭右侧/关闭已保存/重开已关闭、标签条横向拖拽重排、左栏列表纵向拖拽重排、查找匹配全文底色、未保存正文写入 `drafts.json` 并随标签恢复（含编码/行尾/缩进/语言）、本地文件历史（覆盖保存前快照到本壳 `file-history/`，列表/恢复新标签/对比当前/清空；右键标签「设为对比基准」后与另一标签对比并复用补丁导出）、位置历史（Alt+←/→，自动跳过已关闭标签）、`Alt+1`…`Alt+9` 直达第 N 个标签、**词级补全**（`Ctrl+Space` 或工具栏触发；文档标识符前缀 ≥2、去重、按长度/字典序、最多 50 条、大文件 ±10 万字符窗口；上/下/Shift+Tab 选择、Enter/Tab 接受、Esc 关闭、输入后刷新，补全条水平滚动）、Ctrl+S/W/N/F。
- **工作流**：图片转换 / PNG 压缩批量队列（多选或多文件拖放、逐项状态、批量保存全部、路径随偏好重启恢复）、文件夹分析/搜索真实进度（预扫描估算、逐项可取消）、收藏与最近使用、剪贴板智能检测建议条（最多 3 个建议 chip）、完整文件拖放区（多文件拖放逐个载入标签/行） 、执行进度/取消、JSON 多文档标签（右键激活/固定/重命名/关闭，带未保存内容关闭确认）+ 树形视图（复制/发送到 + 字符串叶子 URL/颜色色块/ISO 日期推断 chip，点击复制原值）+ JSONPath + 最近输入历史（固定置顶/删除/二段确认清空）+ 一键修复（报告条）、文本比较多文档标签 + 并排/行内（统一 diff）视图切换 + 双栏行对齐 + F7 差异导航 + 行内长段未变更折叠 + 补丁导出、重复检测结果表/统计/去重/TSV、图片工具 Ctrl+V 剪贴板图片粘贴、文件夹分析结构化报告（扫描/搜索/单文件解析：路径、类型、尺寸、编码、SHA-256 复制与只读源码预览）、正则工作台（匹配表/捕获组、解释树、按行单测、快速参考、模板库、Rust/JS/Python 代码生成）、哈希 Text/File 模式、输出 send-to（发送到文本编辑器时新建「来自其他工具」标签，不覆盖当前标签）、图片与二维码预览（PNG/SVG 导出）、结果另存为、类型化 Toast（成功/信息/失败/警告，悬停暂停）、单实例（二次启动经 `on_open_args` 按调用方 cwd 转发文件参数并聚焦已有窗口）。
- **窗口**：Windows GUI 子系统（不闪控制台）、不透明 CPU-first 表面（`CpuFirst::Only`，规避新版 rune DX12 合成路径在 AMD 驱动上触发后台线程空转；不初始化 GPU）、页面级与整窗 panic 兜底（错误摘要 + 重试，被捕获的 panic 写入数据目录 `panic.log`）、窗口位置/尺寸/最大化跨启动还原、侧栏 167ms 折叠动画、Argus 档滚动条；无头验证（`--snap`/`--tree`/`--script`）绕过单实例锁并直接使用不透明表面确保离屏截图可见。
- **7 档主题**（System / Obsidian / Deep Sea / Twilight / Emerald Night / Daylight / Custom，Custom 可自定义强调色；字族、字号、字重即时生效）与 zh-CN / en-US 双语。
- **更新与发版**：关于页手动检查 `latest.json`（优先 `windows-x86_64-nsis`、其次 `windows-x86_64`，缺失即报错且不回退其他平台）；清单缺签名时在下载前拒绝；安装包下载后与启动前各做一次 minisign 验签（与 Tauri 同一公钥）并按 semver 比对签名版本，失败即删除；失败或缺签名可跳转官方 Releases；NSIS 安装以 `/P /UPDATE` 启动（与 Tauri updater 同口径）；便携包附 SHA256 与 CycloneDX SBOM，exe 内嵌 VERSIONINFO（打包脚本校验版本一致）。
- **数据隔离**：`%APPDATA%\cn.wait.qraft.rune\`，不改写 Tauri/GPUI 的已发布文件。

## 快捷键

| 快捷键                                 | 动作                                        |
| -------------------------------------- | ------------------------------------------- |
| `Ctrl+P` / `Ctrl+K`                    | 命令面板                                    |
| `Ctrl+H`                               | 历史页                                      |
| `Ctrl+Shift+A`                         | 关于                                        |
| `Ctrl+L` / `Ctrl+Shift+C`              | 清空输入 / 复制输出                         |
| `Ctrl+Shift+F`                         | 全局搜索                                    |
| `Ctrl+B` / `Ctrl+Shift+B`              | 折叠 / 展开侧栏                             |
| `Ctrl+Enter`                           | 执行当前工具                                |
| `Ctrl+O`                               | 打开文件（按扩展名路由到编辑器 / 文档工具） |
| `Ctrl+,`                               | 设置                                        |
| `Ctrl+S` / `Ctrl+Shift+S`              | 文本编辑器保存 / 全部保存                   |
| `Ctrl+W` / `Ctrl+Shift+W`              | 关闭标签 / 关闭全部标签                     |
| `Ctrl+N` / `Ctrl+O`                    | 新建标签 / 打开文件                         |
| `Ctrl+Shift+T`                         | 重开已关闭的标签                            |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`          | 下一个 / 上一个标签                         |
| `Alt+Left` / `Alt+Right`               | 位置历史后退 / 前进（跳过已关闭标签）       |
| `Alt+1`…`Alt+9`                        | 文本编辑器直达第 N 个标签（超出夹到末尾）   |
| `F7` / `Shift+F7`                      | 文本比较上一处 / 下一处差异                 |
| `Ctrl+Shift+U`                         | 循环字符命名风格                            |
| `Ctrl+F`                               | 文本编辑器 / Markdown 源码查找替换；其它上下文打开全局搜索 |
| `Ctrl+Space`                           | 文本编辑器内建语言服务补全（符号/关键字/内建 + 词级；大文件只读视图禁用） |
| `F12`                                  | 文本编辑器转到定义（内建语言服务，选中定义符号名） |
| `Ctrl+G`                               | 文本编辑器跳转行（1-based，Enter 跳转）     |
| `Ctrl+D` / `Ctrl+Shift+L`              | 选择下一个匹配 / 选中全部出现               |
| `Alt+点击` / `Ctrl+Alt+↑↓`             | 追加光标 / 上下增加光标                     |
| `Ctrl+Shift+K` / `Ctrl+Shift+D`        | 删除行 / 复制行                             |
| `Alt+↑↓` / `Ctrl+/`                    | 上移下移行 / 切换行注释                     |
| `Ctrl+Shift+[` / `Ctrl+Shift+]`        | 折叠 / 展开当前代码块                       |
| `Ctrl+S`                               | Markdown 保存（另存为在工具栏/文件菜单）    |
| `Ctrl+B` / `Ctrl+Alt+1` / `Ctrl+Alt+2` | Markdown 加粗 / 一、二级标题                |
| `Esc`                                  | 关闭浮层                                    |

## 构建

Rune 为预发布框架，本包固定到上游 `dev` 的 `5cd6a1aea5cf4aabc5ffedd46853a6fdda01ea62` 快照（2026-12-28 16:58 +1100，上游 `dev` 最新；相对第 58 轮记录的 `9c801146bf` 前进至最新 dev：Linux fontconfig 逐字符回退缓存、headless runtime 预算修复、macOS work_interval 与 rune-dbus 并发唤醒修复，并带入 CodeEditor gutter markers / line fills / field menu 能力）：`Cargo.toml`
指向仓库同级的 `.refs/rune`，CI/新机器用 `scripts/fetch-rune-snapshot.sh` 按该 commit 浅克隆。
新快照的 GPU/窗口/布局/SVG 已收归第一方 crate（无 vendored 依赖补丁），`Cargo.toml` 只保留
`sqlformat` 本地补丁；`Cargo.lock` 与快照 `Cargo.lock` 指纹（sha256 `7ddab8f4ca3232a1dd4707eed1a7f1c73346f1ef8309dd818d8c478801dca119`）一起入档保证可复现。

```bash
cd apps/desktop-rune
cargo run --release
```

首次构建需要 Rust 1.99+ 与 Visual Studio C++ 工具链；`.cargo/config.toml` 为
libdeflater 设置了 `CFLAGS=/std:c11`（VS 2026 必需）。开发构建对齐 orbit：
`[profile.dev]` 本壳 `opt-level = 2`、依赖 `opt-level = 3`，`[profile.test]` `opt-level = 2`，
避免未优化的布局/文本/软件绘制导致 dev 启动与交互卡顿（首次编译依赖会变慢）。

`Cargo.toml` 以 `default-features = false` 引入 rune，按本壳实际使用裁剪特性：关闭
`embedded-fonts`（启动时注入系统字体栈 Segoe UI Variable Text / Microsoft YaHei UI / Cascadia Code，
不携带约 1.25 MB 的内嵌 Inter 回退字体），也不启用未使用的媒体/视频播放、PDF 预览、拼写检查与
`web-browser`；保留 `text-full` 完整文本栈、`aat` / `autohint` / `tt-hinting` 上游默认文本塑形与
hinting 质量以及 `retained-paint` / `partial-damage` 跨帧复用与局部
重绘优化；rune-kit 仅启用 `syntax` / `code-editor` / `markdown` / `mermaid` / `math` 以及新快照
按控件拆分的 `menu`（标题栏/右键菜单）/ `shell-layout`（SplitPane）/ `extra-widgets`（快捷键录制器等）
（不编入 chart / node-graph / timeline / table 等 studio 控件）。去字体后的 headless welcome 为
503→523 布局节点 / 558→880 字形（2026-12-22 第 57 轮实测）；`Cargo.lock` 5229 行，与快照 `Cargo.lock`
（sha256 `b60b184d326b36d35c06184cd1ba9e3850265bb608f4f01445e7130fdb1f2315`）指纹一起入档保证可复现。release profile 使用默认 `opt-level = 3` + fat LTO + strip symbols：第 59 轮 `opt-level = "s"` 虽把便携 zip 压到 24.54MiB，但首帧由 30.6ms 回退到约 110ms，已恢复为 3（对齐 orbit，zip 回到约 30.3MiB，仍 ≤31MiB 门禁）。

本包的 `tooling` 特性（默认开启）把 rune 的 `--snap` / `--scene` / `--tree` / `--script` 编进二进制
（约 3.5 MB）；`cargo test`、`check.sh` 与 `cargo run` 默认带它。**发布构建显式排除**：

```bash
cargo build --release --locked --no-default-features
```

打包产物（便携包/安装器）因此不含 headless 工具，体积更小；debug 构建始终带 tooling，无头验证命令
不受影响。

环境变量：

- `QRAFT_RUNE_TIMING=1`：记录进程各阶段启动耗时（`enter run` / `app created` / `first view`）；debug 走 stderr，release（GUI 子系统）写入 `%TEMP%\qraft-rune-start.log`，可用 `QRAFT_RUNE_TIMING_FILE` 覆盖。
- `QRAFT_RUNE_DATA_DIR=<dir>`：覆盖数据目录（测试/无头验证）。
- `QRAFT_RUNE_GPU=1`：关闭默认的 CPU-first 不透明渲染，改用 GPU 路径（对齐 orbit；AMD 驱动升级到 ≥ 32.0.31007.5012 后再启用）。

## 无头验证

以下命令走默认特性（含 `tooling`）；发布打包产物用 `--no-default-features` 构建，不包含这些开关。

```bash
cargo run -- --snap welcome.png --scene welcome
cargo run -- --script scripts/base64.json --frames 120 --every 30 --strip run.png --scene base64
cargo run -- --tree tree.json --frames 1
```

可用场景（共 71 个）：`welcome` `light` `dark` `base64` `json` `image` `large` `color` `qr` `qr-scan` `base64-file`
`markdown` `markdown-rich` `markdown-html` `markdown-math` `markdown-image` `markdown-tabs` `markdown-preview` `markdown-wysiwyg` `markdown-task` `markdown-find` `markdown-external` `markdown-conflict`
`pdf` `pdf-continuous` `pdf-form` `pdf-mark` `image-batch` `office` `office-word` `office-slides` `office-sheet`
`settings` `settings-font` `settings-custom` `about` `update` `about-changelog` `about-components` `palette` `search` `duplicates` `textproc`
`editor` `editor-fold` `editor-tabs` `editor-large` `editor-find` `editor-completion` `editor-language` `editor-minimap` `editor-goto` `editor-tree` `editor-tree-menu` `editor-dirty` `editor-external`
`search-text` `history` `extensions` `en` `titlebar-menu` `compare` `compare-inline` `json-tree` `regex-table` `clipboard` `toast` `settings-tools` `settings-general` `folder-file` `json-repair`。
`pdf` / `office` 场景分别读取
`QRAFT_RUNE_PDF_SAMPLE` / `QRAFT_RUNE_OFFICE_SAMPLE` 指向的样例文件。
`markdown-math` 的 KaTeX 在位图/真实窗口中由后台线程渲染，截图需加 `--realtime`。

## 质量门禁

```bash
bash scripts/check.sh                                  # fmt --check + clippy -D warnings + test
node ../../scripts/check-rune-parity.mjs               # 工具/版本/快捷键/占位对齐
node ../../scripts/check-rune-parity.mjs --release     # 追加发版接线/日志/脚本/SBOM/生成物/编译作业校验（共 24 项）
powershell -NoProfile -ExecutionPolicy Bypass -File ../../scripts/rune-a11y.ps1  # 真实 UIA 树走查（非 NVDA；75 节点 / 35 交互 / 0 未命名）
```

`check-rune-parity` 同时是 CI 的 `rune-static` 作业；完整编译/测试另由 `.github/workflows/rune-compile.yml` 在预置 rune 快照的自托管 runner（标签 `rune-dev`）上执行。托管 runner 由
`.github/workflows/rune-hosted-compile.yml` 用 `scripts/fetch-rune-snapshot.sh` 按固定 commit 浅克隆后做诊断编译（Windows 跑 `check.sh`，Linux/macOS 跑 `cargo check`，`continue-on-error`）。报告写入
`prd/rune-migration/parity-report.md`（`--write` 刷新）；三壳统一报告见
`node ../../scripts/three-shell-parity-report.mjs`。正式发版仍由本地/`rune-dev` 机器强制执行。

## 打包与发版

```bash
cargo build --release --locked --no-default-features
node scripts/package.mjs
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-installer.ps1
# dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip
# dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip.sha256
# dist/Qraft-<ver>-Windows-Amd64-Rune-Setup.exe
# dist/Qraft-<ver>-Windows-Amd64-Rune-Setup.exe.sha256
# dist/qraft-rune-sbom.cdx.json
```

打包脚本读取 exe 的 `FileVersion`（`build.rs` 注入）并与 `package.json` 比对，
不一致直接拒绝；zip 内含 exe / README / VERSION / SBOM。安装器为 NSIS currentUser
（与 Tauri/GPUI 同级形态，只写 HKCU），makensis 依次取 `-Makensis` / PATH /
Tauri 自带路径；ProgID 与 40 个扩展名由 `scripts/check-rune-installer.mjs` 与
`file_assoc.rs`、`tauri.conf.json` 三方对账，体积预算 24MB。

便携包含 `qraft-rune.exe`、`README.md`、`VERSION.txt`；只发布 Windows x64。
完整流程（版本规则、灰度、回滚）见 `prd/rune-migration/04-release-process.md`，
发版勾选项见 `docs/release-checklist.md` §8。

## 已知边界

- 视频转 GIF 依赖 Windows Media Foundation；非 Windows 返回明确错误，不打包 ffmpeg。
- 大文件哈希在后台单趟流式读取并支持取消；图片处理仍按内存预览，超大文件请使用专门工具。
- 编辑器行号槽、括号配对与缩进折叠已接入；超过 2 万行关闭行号槽与折叠，超过 1.5 MB 关闭折叠与语法高亮，避免大文件每帧重建装饰。多光标支持 Alt+点击、Ctrl+Alt+↑/↓、Ctrl+D 与 Ctrl+Shift+L；行操作见上。标签数 ≥6 时动作区显示「全部标签」下拉（可切换/关闭当前项），横向滚动保留。右侧文档缩略图（96 桶采样、当前视口高亮、点击跳行）可在设置关闭，超过 2 万行或 1.5 MB 自动隐藏；`Ctrl+G` 打开跳转行条，查找条支持 Enter/Shift+Enter 与 `k / n` 匹配序号；词级补全、悬停提示与内建语言服务已接入（`Ctrl+Space`/工具栏；符号→关键字→内建语义补全优先、`F12` 转到定义、状态栏诊断徽标：JSON 语法错误/括号配平/未闭合 Markdown 围栏；悬停显示分类、文档、出现次数与行号，Esc 关闭），编辑器顶部 24px 粘性作用域条显示滚出视口的当前函数/类型/标题；外部 LSP 协议未接入，缩进参考线未做，自动换行、当前行高亮（含行号槽）与状态栏编码/行尾/缩进/语言已接入。
- popout 独立窗口与主窗口**实时同步**：打开时带入正文/字段/输出，编辑后 400ms 内互相同步（不切走主窗口当前页面），关闭时回写最终快照；两窗口同时修改同一工具以最后一次编辑为准（超大文本 >1 MB 只走关闭回写）。
- PDF 连续页只挂载可视行并只保留视口附近 4 页位图，远离视口的页在滚动时重新渲染（对齐 Tauri pdfjs 只渲染可见页）。PDF 表单保存写 `/V` + `NeedAppearances`（由阅读器重建外观流）；标注直接画入页面内容流，与 Tauri pdf-lib 同为「写盘后不可再编辑」。
- 设置支持 7 档主题与 Custom 强调色、本机系统字体枚举（Windows 读取字体注册表，非 Windows/读取失败回退内置字族）、界面/代码字族、5 档字号（0.875×–1.375×，经整体缩放生效）与 5 档字重（相对常规 400 的全局偏移）、27 项快捷键录制与编辑器选项（行号、当前行高亮、自动换行、空格缩进、缩进宽度）；字族未安装时按系统回退。
- 查找匹配用语法 spans 追加 `Span::bg` 实现全文底色（>1.5 MB 或 >5000 匹配降级为计数 + 多光标）；逐处导航仍用上下箭头。
- JSON 修复只做语法确定的变换（围栏/注释/单引号/裸键/常量/尾逗号/缺逗号冒号/括号/NDJSON），修不动如实报告；报告条只显示处数，Tauri 的错误定位 chip 与逐项动作明细未做（rune-kit 编辑器无波浪线绘制钩子）。
- 更新模态从官方 GitHub Releases 下载并启动安装包；它安装的是发布版 Qraft，不替换本仓库的 rune 开发二进制。
- 文件关联仅 Windows 当前用户（HKCU），只写 OpenWithProgids，不抢占默认打开方式。
- Base64 音视频/PDF 解码仅提供文件信息与另存（rune-kit 未启用媒体播放控件，不做内嵌播放/预览）；图片解码走图片预览。
- 执行模型为显式「执行 / Ctrl+Enter」（文本处理操作按钮即时执行），不随输入自动防抖重算；输入改动后需再次执行刷新结果。
- 正则工作台补齐解释/单测/调试器（逐位置 match/skip/fail 步骤，最多 500 步）；文本比较差异块支持双向复制（含纯插入/删除与 CRLF）。JSON 数组表格（排序/CSV/TSV）、JSON 历史（固定/删除/清空）、JSON 文档标签（固定/重命名/关闭确认）、JSON 目标格式转换（YAML/XML/TOML/JSON5/Properties/URL/CSV）与大整数/长小数精度告警、JSON 树逐节点复制 JSONPath 与展开/折叠全部、证书/公钥 DER 输入与私钥元数据、文本比较隐藏未变更/行内差异/相似度、文本处理 7 项统计与复制、IPv4 类别/作用域/二进制掩码、全局搜索工具配置字段与设置字段锚点、主题/字体档位已补齐。
- PDF 已渲染页面位图（50%–300% 缩放，支持 25% 步进与 75/100/150/200% 快捷档，单页/连续页两种模式）、跨页全文搜索与连续页当前页同步、支持导出当前页 PNG；表单保存只写值并置 `NeedAppearances`（外观流交给阅读器重建），不新增/删除字段；标注写盘后是页面内容、不可再编辑。Office 页面为解析模型视图：Word 阅读视图按 `office_layout.rs` 还原标题样式/对齐/缩进/段间距/粗斜下划线删除线/字号/颜色/高亮/表格跨列与底纹/嵌入图片并保留大纲定位与统计，未编辑导出原样保留原 DOCX、编辑后保存走原文档段落重写保留 pPr/rPr；工作表按 xlsx `cols`/`mergeCells` 还原列宽、合并单元格与数字右对齐并保留行号/粘性表头/双向滚动虚拟滚动（解析上限 2000 行，仅挂载可视行）；幻灯片为标题/文本画布并解析渲染嵌入图片（240×135 contain，动画与参考壳同边界）；导出含全部已解析行。Office 多文档以标签页并列，导出/复制/单元格编辑针对当前激活标签。
- Markdown 预览支持 Mermaid 与 KaTeX；内联 HTML 走白名单转换（`b/i/code/a/img/br/h*/ul/li/blockquote/hr` → Markdown，`script/style/iframe/object/embed` 整段丢弃、脚本 URL 拒绝），不做任意 HTML 渲染。新增所见即所得「富文本」视图（`rune-edit` 富文本模型承载标题/段落/引用/列表/代码块/分隔线与粗斜删码/链接内联，双向序列化并保留代码围栏语言；表格按 `▦/▥` 行编码结构化编辑、图片与行内/行间公式为原子 pill、任务列表可一键切换，HTML 块编码为可编辑 `qraft-html` 代码块并可原样写回），预览支持 front matter 属性表、GitHub alerts、任务框点击写回源码与外链打开。多文档标签、源码/分屏/预览/富文本视图、五套预览主题、大纲导航、状态栏、富文本/HTML 源码复制与工作区持久化（`prefs.json#markdownWorkspace`）已与 Tauri/GPUI 对齐；预览本地/相对/`file://` 图片（远程图片仅显示 alt、不联网）与点击打开灯箱、内容宽度窄栏/自适应切换已落地；**源码查找/替换与外部修改/保存冲突处理已补齐**（预览内查找直接高亮命中并区分当前命中，`Ctrl+F` 保留预览、富文本切到分屏定位源码命中）；源码编辑器使用 rune-kit `CodeEditor`（语法高亮、自动换行、固定视口内部滚动），不含 Monaco 级 LSP/Minimap/吸顶。
- **窗口材质**：为规避新版 rune DX12 合成路径在 AMD 驱动（32.0.21045）上触发驱动后台线程持续空转（空闲 CPU ~100%），主窗口与 popout 默认走不透明 CPU-first 表面（`CpuFirst::Only`，不加载 D3D12/AMD 驱动模块，并关闭滚轮滑行）；驱动升级到 ≥ 32.0.31007.5012 后可设 `QRAFT_RUNE_GPU=1` 启用 GPU 路径。Windows 11 Mica 透明材质暂时停用，界面视觉以不透明主题表面呈现（与无头快照一致）。
- 欢迎页与侧栏无键盘焦点环以外的 Tab 导航增强；历史页已支持 ↑/↓/Enter；PDF/Office/Markdown 标签支持 `Ctrl+Tab` / `Ctrl+Shift+Tab` 切换、Enter/Space 激活、中键关闭与激活标签自动滚入可视区；全文按钮已补 `.press_on_return()` 键盘激活。
- 与 Tauri 的能力差异仅剩既有上游与外部边界：编辑器本地文件历史与标签对比、文本比较多文档标签与交换两侧、重复检测结果表/TSV 导出、文件夹分析结构化报告区（含单文件解析）、全局搜索字段索引/逐文件替换、图片工具剪贴板粘贴、单实例文件转发均已落地（见上方功能清单）；其余差异限于 rune-kit `CodeEditor` 未提供的绘制钩子（吸顶/参考线）、外部 LSP 协议（内建符号/语义补全、F12 转到定义与诊断已接入）、Tauri 侧 Monaco 专有能力与 NVDA/IME 真机等既有边界（见上）。
