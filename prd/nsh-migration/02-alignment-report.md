# 02 · desktop-nsh 对齐报告（功能 / 界面 / 工艺 / 发版）

> 基线：Qraft `0.3.8`（`main`）· 第四壳 `apps/desktop-nsh`（N10 收口，2026-12-20）
> （**nsh 0.10.1 CLI / nsh-core 0.10.1 / nsh-base 0.10.1 Kit**；TSX 界面 + Rust nshm `ext/qraft-native`）
> 参考：布局/信息架构以 Qraft Tauri / GPUI 为真相源；组件工艺、动效、运行时质量以现有
> Linear 设计语言与 Argus 节拍为基准；功能清单逐项对照 GPUI / Tauri。
> 生成/复跑：`node scripts/check-nsh-parity.mjs`、ext `cargo test`、`nsh check`、`nsh test`、
> `nsh package`、`scripts/nsh-perf.ps1`。N9 轮次详情见 §8，N10 全量对齐见 §9。

## 1. 自动校验结论

```text
node scripts/check-nsh-parity.mjs           # 12/12 PASS（nsh 0.10.1 CLI + TSX 混合 + N9 + N10 全量项）
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check                        # exit 0
cargo clippy --all-targets -- -D warnings   # exit 0
cargo test --locked                         # 263 passed（含 46 工具样例冒烟）
cd apps/desktop-nsh
nsh check                                   # 0 type errors
nsh test                                    # 294 passed（Rust 263 + TSX 31，独立进程引擎）
nsh build --release                         # bundle 字节码
nsh package --target windows --out .nsh/out # Qraft/Qraft.exe + nsh/ + Qraft-0.3.8-windows-x86_64.zip
```

## 2. 框架与约束

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 最新 nsh / nsh Kit | `nsh 0.10.1 (b799cb0)` CLI；`nsh-core 0.10.1`；`nsh-base`（TSX 侧 `Editor`/`highlight`/`math`）；`nsh.lock` 锁定路径 nshm | `nsh.json`（`"nsh": ">=0.10.1"`、`features: editor/highlight/math`）、ext `Cargo.toml`、`nsh.lock` |
| 写作方式 | 界面/交互/状态/工作区全部 TSX（`App.tsx` + `src/` 30 个源文件，含 42 个专用工具视图）；重计算与系统能力在 Rust nshm `ext/qraft-native`（19 个 `.rs`） | `check-nsh-parity` 第 4/9/10 项 |
| 无其它 UI 框架/组件库 | TSX 仅导入 `nsh`、`nsh/*`、`qraft-native` 与相对模块；无 React/Tauri/GPUI/egui/iced/Slint/miuix/electron | `check-nsh-parity.mjs` 依赖扫描 |
| 共享逻辑单一源 | ext `#[path]` 只读复用 GPUI/Rune 纯逻辑（`logic.rs`）与 GPUI `prefs.rs` | `ext/qraft-native/src/logic.rs` |
| 独立 workspace | ext crate 自带 `[workspace]`；不拖慢根 workspace / 其它壳构建 | `ext/qraft-native/Cargo.toml` |
| 数据库/引擎复用 | `qraft-core`（10 后端工具 + 流式执行器）+ `qraft-runtime`（路径/配置/历史/文件历史/大文件行窗口/文本编码） | `cargo test` 46 工具冒烟 + 大文件/历史单测 |
| 本地优先 | 唯一出网：更新检查（`nsh/updater` GitHub Releases 清单白名单 + Rust 回退 `latest-nsh.json`）；TSX 无 fetch/WebSocket；无遥测 | `check-nsh-parity` 第 7 项 |
| 目录单一源 | 48 条（46 工具 + 2 特殊页），`#[path]` 复用 GPUI 生成物，经 `Qraft.bootstrap()` 下发 TSX | `ext/.../catalog.rs`、`src/catalog.ts` |
| 双语 | GPUI 2342 键中英表 + nsh 补充文案 511 条（`EXTRA`）与 13 条 `EXTRA_KEYS`；TSX `t()/tFmt()` 与 Rust `tr()` 全命中 | `check-nsh-parity` 第 5 项 |
| 0.10 能力 | TSX 直接使用 `nsh/base`：`Editor`、`TextView`、`RichEditor`+`StarterKit`/`TableKit`、`DiffView`、`List`、`ResizablePanelGroup`、`Select`、`Popover`、`ContextMenu`/`Menu`、`PanResponder`、`Switch`、`Input`、`Button`；`nsh`：`Scroll` + `ScrollRef`、`Clipboard.write({text, html})`；`nsh/desktop`：自定义标题栏窗口拖拽、`Window.open` popout、`Application` 单实例/打开文件；`nsh/updater`：检查/下载/安装/退出安装；`onFileDrop` 拖放 | `src/shell.tsx`、`src/workspaces/*`、`src/views/*` |

## 3. 界面与交互（Linear 设计语言 + Qraft 布局）

| 维度 | 规格 | TSX 落地 | 状态 |
| --- | --- | --- | --- |
| 窗口 | 默认 1200×800；最小 720×480；隐藏系统标题栏 32 px | `nsh.json` `window` + `currentWindow()` + `desktop={{ windowDrag: true }}` + `titleBar()` 区域 | 已对齐 |
| 标题栏 | 32 px；品牌 + 居中浮层/工具名 + 原生窗控 | 品牌 Logo/Qraft、居中动态标题、Windows 原生 caption buttons | 已对齐 |
| 侧栏 | 224 / 56 px；52 px 顶栏；所有工具/编辑器/收藏/8 分类/底部三项 | 展开 + 折叠 rail；<760 px 自动 rail；搜索过滤；分类展开持久化 | 已对齐 |
| 欢迎页 | Hero + 4 统计 + 最近/收藏 + 分类行网格 + 反馈栏 | 响应式 1–4 列行布局（28 px 图标盒 + 15 px 名称 + 14 px 单行副标题），宽 220+ | 已对齐 |
| 工具页 | 配置栏（96 px caption 微标签）+ 左右分栏 + 空态/样例/文件选择/保存结果/图片预览 | 46 工具全专用视图/工作区（42 专用 TSX 视图 + 4 工作区；`ResizablePanelGroup`、ConfigRow、auto-run、extra 行/表、图片预览、文件通道、Send-to、批量另存目录） | 已对齐 |
| 文本编辑器 | 多标签 + 打开编辑器列表 + 语法高亮 + 查找替换 + 持久化 | `nsh/base` Editor + 侧栏（可拖拽 140–360）+ 编码/EOL/缩进/语言格式 Popover + 大文件只读 + 外部修改/冲突三选 + 标签固定/右键/重命名/移动/重开 + 查找替换 + 脏关闭三选 + `editor-workspace.json` 合并写回 | 已对齐（无 LSP/Minimap） |
| Markdown | 多标签 + 大纲 + 5 主题 + 源码/分屏/预览 + Mermaid/KaTeX + 导出 | `nsh/base` TextView + Editor；完整格式工具栏 + front matter 标签条 + 复制富文本/HTML 源码 + 标签固定/右键/重命名/移动 + Rust `mermaid-svg`/`html`；同 key 持久化（800 ms 节流） | 已对齐（非 WYSIWYG） |
| PDF | 多标签 + 页面渲染 + 缩放 + 表单 + 标注 + 提取/合并/导出 | hayro 后台栅格化 + 按页懒渲染连续滚动 + 滚轮缩放 + 50–300% 缩放/适合宽度；AcroForm/叠加标注/点击落点、页面 PNG/JPEG 导出、合并已开标签、脏关闭确认 | 已对齐（无侧栏缩略图） |
| Office | 多标签 + docx 段落编辑 + xlsx 单元格编辑/导出 + pptx 大纲 | Rust `calamine`/`office_edit`/`office_export` 解析与写回；TSX 标签类型图标 + 详情条 + 脏关闭确认 + 网格/段落/大纲视图 | 已对齐（不还原版式） |
| 文件交互 | 打开/保存对话框 + 拖放 + 文件关联 + popout | 根视图 `onFileDrop`；Rust `pick_paths`/`pick_save_path`；HKCU 40 扩展名关联 + NSIS 对称注册；`Window.open` popout | 已对齐 |
| 主题 | Linear 亮 / 暗两套令牌（旧 7 色板 ID 兼容）；跟随系统/亮/暗 | `theme.json` + `setTheme`（light/dark 全 token）+ `setColorScheme`；运行时跟随系统外观 | 已对齐 |
| 动效 | 83/167/250/200 ms；hover/press 即时反馈；减少动效 | `motionMs()` 联动「减少动效」开关（0 ms）；过渡 167 ms、Toast 5 s、侧栏 167 ms | 已对齐 |
| 浮层 | 命令面板、全局搜索、设置 880×600、关于、扩展、历史、更新、Toast | 全部 TSX 实现；Esc 关闭、↑↓ 选择、Enter 确认；Toast 5 s 自动消失 | 已对齐（新增面板 ↑↓/Enter） |
| 设置 | 主题/字体/通用/关于 4 分节 + 语言 + 字体族 + 减少动效 + 文件关联 | 5 分区设置（主题自定义 accent/字体枚举选择/字号字重/通用/工具设置/快捷键捕获重绑）+ 关于 4 分区（信息/更新日志/许可/组件）；字体族与字号落到根主题 token | 已对齐 |
| 状态持久化 | prefs + config tool_prefs + editor workspace | `prefs.json` ↔ `shell_ui`、`markdown_preview_docs_v1`/`markdown_editor_ui_v1`、`editor-workspace.json` 合并写回 | 已对齐 |
| 窗态 | `.window-state.json` 共享格式 | 尺寸/位置/最大化还原（屏幕夹取、系统缩放换算）+ `boundsChange`/`modeChange` 250 ms 节流保存 + `quit`/`closePress` 兜底 | 已对齐 |
| 无障碍 | role/label/开关状态 | `Button`/`Switch`/输入/侧栏行/图标按钮带 `accessibilityLabel`；NVDA 真机未测 | 基础对齐 |

## 4. 功能覆盖（46 工具 + 2 页）

与 GPUI / Tauri 目录 `toolId` 100% 一致（48 条）；ext Rust 测试 `all_46_tools_pass_smoke_samples`
逐工具执行样例 46/46 PASS。后端 10 项直连 `qraft-core`。46 工具全部具备专用 TSX 视图或文档工作区：
42 个专用视图（N10 补齐格式化/校验 5、生成器 6、编解码/转换/媒体 6，文本比较改用 `DiffView`）+
4 个文档工作区（文本编辑器 / Markdown / PDF / Office）：

| 类别 | 工具 | nsh 实现 | 深度/边界 |
| --- | --- | --- | --- |
| 编解码 | Base64 / JWT / HTML / GZip / Basic Auth / 证书解码 / 公钥解析 | 全部专用视图：Base64/JWT/证书/公钥（多模式/文件通道/预览/结构化行/有效期）；HTML 三模式、GZip 压缩比/文件通道/保存、Basic Auth 双字段解码 | 证书不做签名链校验（与 GPUI 同口径） |
| 测试 | 正则 / XML-XSD | 正则实验室专用视图（flags/匹配表/替换/测试/代码生成/调试/解释/模板）；XSD 专用视图（双输入校验/问题列表/行定位） | 支持良构 + XSD 1.1 |
| 格式化 | JSON / TOML / SQL / XML / YAML / 文本处理 | 全部专用视图：JSON 树/JSONPath/历史/修复；XML/YAML/TOML/SQL 格式化 + 统计 + 错误行定位；文本处理 33 变换 + 查找替换/提取/词频/统计 | 视觉与 Tauri 对齐 |
| 生成器 | 哈希 / UUID / ULID / NanoID / 密码 / Lorem / HMAC / OTP / AES / 二维码 / 视频转 GIF | 全部专用视图：哈希文件通道、UUID/ULID/NanoID 参数与字母表校验、密码强度/熵/批量、Lorem 重生成、HMAC 掩码/必填、OTP 倒计时/校验、AES 错误面板、二维码 SVG/PNG/扫描、视频转 GIF 进度/预览/保存 | Media Foundation 解码 + GIF 编码；视频预览 ≤16MB |
| 图像 | 色盲模拟 / 格式转换 / PNG 压缩 / 元数据 | 全部专用视图（缩放/质量/背景/有损量化/抖动/预览/批量逐张保存 + 批量另存到目录/结构化元数据/EXIF/文本块/chunks） | 批量另存到目录已支持 |
| 文本/编辑器 | 文本比较 / Markdown / 列表比对 / 重复行 / 文件夹分析 / 文本编辑器 | 比较用 `DiffView`（并排/统一/忽略空白/hunk/统计/补丁）；列表/重复/文本处理专用视图；文件夹分析流式进度/取消；Markdown（源码/分屏/预览/所见即所得）与文本编辑器为专用工作区（大文件流式/本地历史/目录树/DiffView 对比） | 编辑器见 §4.1 边界 |
| 文档 | PDF / Office | PDF 与 Office 为专用 TSX 工作区（连续懒渲染/表单/落点标注/导出/编辑；docx/xlsx/pptx） | 见 §4.1 |
| 转换器 | Cron / IPv4 子网 / JSON↔CSV / IP 解析 / 时间戳 / 进制 / JSON 表格 / 颜色 | 全部专用视图（Cron 预设/前后 N 次/时区；IPv4 全字段+子网划分 / IPv6 / 归属地白名单；JSON↔CSV 下载；JSON 表格排序/TSV/MD；进制 2–36/位宽；时间戳/颜色/时区） | 全部本地 + 白名单查询 |
| 特殊页 | 扩展 / 设置 / 历史 / 关于 / 更新 | 内置扩展清单、5 分区设置（5 套色板预设 + 自定义 accent）、虚拟化历史 `List`、关于 4 分区、更新弹窗（`nsh/updater` 下载/安装/退出安装 + Releases 回退） | 历史上限 `maxHistory` 全量虚拟滚动 |

### 4.1 与 GPUI / Tauri 的已登记能力边界（缺位即登记，不冒充）

1. **编辑器**：`nsh/base` Editor 提供语法高亮、折叠、多光标、查找替换、软换行、缩进设置与
   `editor-workspace.json` 持久化；编码/外部修改/冲突三选/本地文件历史/目录树/大文件流式只读窗口
   （行锚点 + 行窗口 + 搜索 + 进度/取消）已对齐；无 Tauri 的 LSP 语义补全 / Monaco / Minimap /
   粘性滚动 / 括号对着色（设置项显式标注上游边界）；大文件只读不写回；目录树交互仅真机冒烟，
   未进无头用例（底层 `files.*` 路由有 Rust 测试）。
2. **Markdown**：TextView 原生预览支持 CommonMark/GFM 表格、任务列表、脚注、KaTeX
   （`nsh.json features` 的 `math`）、Mermaid 围栏 → 内联 SVG；源码/分屏/预览 + `RichEditor`
   所见即所得（markdown 插件、失焦防抖回写、工具栏/大纲联动）；与 TipTap 全扩展生态仍有差异
   （脚注/自定义容器/Mermaid 源码内编辑走源码或分屏）。
3. **PDF**：hayro 页面位图 + 连续滚动按可见范围懒渲染、滚轮缩放、点击落点标注、PNG/JPEG 导出、
   合并已开标签、脏关闭确认；AcroForm 读写不重建外观流、标注为增量内容流；上限 100MB；无侧栏缩略图。
4. **Office**：docx 段落文本写回（保留段落/首个 run 样式）、xlsx 单元格编辑与最小
   OOXML 导出、pptx 大纲、标签类型图标/详情条/脏关闭确认；不还原版式、不改 docx 表格结构。
5. **图像/媒体**：专用视图提供预览、参数、批量逐张执行/保存与批量另存到目录、结构化元数据
   （EXIF/文本块/PNG chunks）；视频转 GIF 依赖 Windows Media Foundation，支持 GIF 重编码。
6. **文件关联/多窗口**：消费 `[file]` / `--open`（首次启动与 `secondInstance`），HKCU OpenWith
   （40 扩展名，可撤销），NSIS 安装器对称注册；工具支持 popout 独立窗口（`Window.open`，共享全局信号）。
7. **自动更新**：接入 `nsh/updater`（`checkForUpdate` / `downloadUpdate` 进度 / `installAndRestart` /
   `installOnQuit`）与 `latest.json` GitHub Releases 清单，保留 Rust `latest-nsh.json` 回退与
   Releases 页手动入口；未配置 `updater.publicKey`（清单不验签，签名密钥由发布流水线后续接入）；
   在线下载/安装/验签未在已发布 Release 上端到端实测。
8. **平台**：仅 Windows x64（GTK/AppKit 后端未在本机验收）。
9. **可访问性**：role/label 基础接线；未做 NVDA/IME 真机清单。
10. **其他细节**：文件夹分析为 Rust 后台流式任务（进度轮询 + 取消令牌）；历史页改用 `nsh/base`
    `List` 虚拟化并支持点击回填；Office 旧格式以引导提示呈现。

## 5. 发版流程对齐

| 环节 | GPUI/Tauri 标准 | nsh 落地 | 状态 |
| --- | --- | --- | --- |
| 版本单一来源 | package.json → 6 处 | 7 处（含 `apps/desktop-nsh/nsh.json`）；bump / verify-release-tag | 已对齐 |
| CI | fmt/clippy/test + 静态门禁 | `ci-nsh.yml`：nsh 0.10.1 + parity + ext fmt/clippy/test + `nsh check` + `nsh test` + `nsh build --release` | 已对齐 |
| 打包 | 便携归档 + NSIS + SHA256 + manifest | `nsh package --target windows` + `package-windows.mjs`（便携 zip + 更新归档 + `latest.json`/`latest-nsh.json` + CycloneDX 1.5 SBOM + SHA256SUMS）+ `package-nsh-installer.ps1` + `nsh-installer.nsi`（目录包 + 40 扩展名关联） | 已对齐 |
| 发布流水线 | tag 门禁 → 矩阵构建 → 资产校验 → Release | `release-nsh.yml`（tag 审计 → Windows ext release 测试 + nsh check/test + nsh package + 打包 + 校验 → publish） | 已对齐 |
| 灰度/回滚 | rc soak + 资产级回滚 | `01-release-process.md` §5–§7 | 已对齐 |
| 定期对标 | 每周 parity 报告 | `check-nsh-parity.mjs` 纳入 CI | 已接线 |

## 6. 性能与资源

`03-verification-log.md` 记录 release 包启动 / RSS / 空闲 CPU 读数：N9 收口 3 轮中位启动
453.8 ms / RSS 84.05 MB / 0%；N10 最终笔 `Qraft.exe` 81,089,024 B（77.33 MiB）、便携 zip
32,712,270 B（31.20 MiB），3 轮中位启动 **419.5 ms**（587.4 / 419.5 / 375.7）、RSS **85.35 MB**、
空闲 CPU **0%**（`BUDGET_OK`）。结构上：
工具执行在 Tokio 阻塞线程 / `qraft-core` 执行器；PDF 栅格化走阻塞线程 + PNG data URI 按可见页懒渲染缓存；
Markdown Mermaid 结果按源码哈希缓存（16 条）；图片预览按内容哈希缓存；
编辑器/Markdown 持久化 800 ms 节流；主题 `setTheme` 仅在字体/强调色变更时调用、外观跟随
`setColorScheme` 原生切换（不在每次状态变更重建）；编辑器状态栏格式 Select 经 Popover 按需挂载；
列表使用 `Each` 键控更新，欢迎页/侧栏/工具栏按信号粒度刷新。

## 7. 结论

- **框架/目录/发版**：nsh 0.10.1 + nsh Kit 为唯一 UI 栈，界面全面 TSX 化、重计算驻 Rust nshm；
  46 工具目录覆盖并可执行（Rust 与 TSX 无头测试双覆盖），7 处版本同步、CI/打包/发布/回滚与
  GPUI/Tauri 同构。
- **界面/交互**：Qraft Linear 设计语言与布局对齐；46 工具全专用视图/工作区、4 个专用 TSX 工作区、
  文件拖放/对话框/文件关联/popout/更新链路/主题色板/双语齐全（N10 详见 §9）。
- **功能深度**：§4.1 登记项保持边界（Monaco 专有/在线更新验签/PDF 外观流等），未宣称完全等价。

## 8. N9 对齐收口（2026-12-19）

> 计划与原子节点见 `04-n9-parity-completion-plan.md`；逐项验证见 `03-verification-log.md` §9。

| 维度 | N9 落地结果 |
| --- | --- |
| 技术栈 | nsh 0.10.1 CLI + nsh-core/nsh-base 0.10.1；零 WebView、零第三方 UI 框架（parity 扫描）；TSX 23 源文件 + ext Rust 19 文件 |
| 设置 / 关于 | 设置 5 分区（主题 system/预设/自定义 accent/色板、字体枚举搜索/UI·Mono/5 字号/5 字重/预览、通用 maxHistory/confirmOnClear/语言/智能检测、工具设置编辑器 8 项+命名风格+JSON 缩进、快捷键 27 项捕获/保存/恢复默认）；关于 4 分区（信息/双语更新日志/许可/组件）；`prefs.json` 双向持久化 |
| 壳层交互 | 剪贴板 8 类启发式检测 + 顶部提示条预填；Send-to（6 目标，含全部专用视图与通栏）；命令面板检测/动作/工具分组与计数；全局搜索功能模式（工具/设置/页面）+ 文本模式（打开标签搜索/大小写·全词·正则/全部替换）；侧栏右键 popout/收藏排序；历史相对时间与确认清空；引导标签右键固定/重命名/移动/关闭与中键关闭；Alt+1..9 与 Ctrl+Tab |
| 工具引擎 | `ToolSpec` 支持 Select/Password/multiline/条件可见/auto-run；`extra`/`alerts` 透传；46 工具参数/处理对齐 Tauri（含新增编码文本路由与 PDF 导出 format）；25 专用视图 + 17 通用面板 |
| 编辑器工作区 | 编码探测与切换（UTF-8/BOM/GB18030/Big5/Shift-JIS/EUC-KR/Windows-1252/UTF-16 LE·BE）、EOL、缩进、语言 Popover；大文件只读；外部修改轮询/保存冲突三选（覆盖/重载/取消）；标签固定/右键/重命名/左右移/关闭/重开；换行与字号持久化；查找替换；`editor-workspace.json` 合并写回 |
| Markdown 工作区 | 完整格式工具栏、front matter 解析与新文档标签条、复制富文本/HTML 源码、导出 HTML/MD、标签固定/右键/重命名/移动、5 主题、大纲、Mermaid/KaTeX、hydration 防竞态覆盖 |
| PDF 工作区 | 按可见范围懒渲染连续滚动、滚轮缩放/Ctrl 缩放、50–300% 与适合宽度、点击落点标注、文本/便签/高亮/删除线、AcroForm、页面 PNG/JPEG 导出、提取、合并文件/合并已开标签、文本视图、脏关闭确认 |
| Office 工作区 | 标签类型图标、详情条、Word 段落编辑、Excel 网格编辑/导出/当前表 CSV、PPT 大纲、文本复制/导出、旧格式提示、脏关闭确认 |
| 布局 / 动效 / 主题 | Linear 亮暗令牌与旧色板兼容；`applyThemeTokens` 将 font-sans/font-mono 落到根主题，`setFontScale` 字号档位；减少动效经 `motionMs()` 归零过渡；`nsh/base` Select/Popover/ContextMenu/Menu/Switch/Editor/TextView/ResizablePanelGroup 原语；新视图空态双向居中与 `min-h-0` 滚动链修复 |
| 自动化验证 | parity **11/11**；ext **260**；`nsh test` **283**（Rust 260 + TSX 23）×2；`nsh check` 0；根 cargo fmt/clippy/test 0；Tauri 薄壳 fmt/clippy/check 0；前端 prettier/lint/typecheck 与全量测试（1 例高负载超时、隔离重跑通过） |
| 打包 / 性能 | 见 `03-verification-log.md` §9.2：release runner（fat LTO 51m55s）→ `Qraft.exe` 74,454,016 B（71.00 MiB）；便携 zip 30,191,167 B（28.79 MiB，SHA256 `83b9e431…8ee0`），资产校验 PASS；3 轮性能中位启动 **453.8 ms**、RSS **84.05 MB**、空闲 CPU **0%**（`BUDGET_OK`）；release exe 独立启动窗口标题 `Qraft` |

## 9. N10 全量对齐与生产级交付（2026-12-20）

> 计划与节点见 `05-n10-full-delivery-plan.md`；逐项验证读数见 `03-verification-log.md` §10。

| 维度 | N10 落地结果 |
| --- | --- |
| 技术栈 | `nsh 0.10.1` CLI + `nsh-core`/`nsh-base`/`nsh-updater` 0.10.1；零 WebView、零第三方 UI 框架；TSX 30 源文件 + ext Rust 19 文件；采用 0.10.1 原语 `RichEditor`/`DiffView`/`List`/`Menu`/`PanResponder`/`nsh/updater` |
| 46 工具全专用 | 17 个通用面板工具全部改专用视图：格式化/校验 5（XML/YAML/TOML/SQL + XSD 双输入问题行）、生成器 6（UUID/ULID/NanoID/Password 强度熵/Lorem/HMAC 掩码算法）、编解码/媒体 6（AES/Basic Auth/GZip 文件通道/HTML 三模式/IPv4 子网划分/Video→GIF 预览保存）；文本比较与编辑器对比统一 `DiffView`（并排/统一/忽略空白/hunk/统计/补丁） |
| 文档工作区 | Markdown 新增所见即所得（`RichEditor` + StarterKit/TableKit + markdown/search 插件，失焦防抖回写，工具栏/大纲/front matter/导出/富文本保持）；PDF/Office 多标签拖拽排序；四工作区标签栏统一拖拽排序（`PanResponder`） |
| 编辑器 | >2MB 大文件流式行窗口只读查看（后台扫描进度/取消、行锚点窗口、虚拟行、分组行、跳转、全文搜索、复制行）；保存前本地文件历史快照 + DiffView 对比当前/恢复/清空二段确认；懒加载目录树（新建/重命名/删除/定位/复制路径/展开持久化）；命名风格循环/切换、编辑位置前进后退、全部保存/关闭/重开/查找/对比跳转等全量快捷键接线；标题栏 File/View 菜单；工作区与 GPUI 同格式持久化 |
| 壳层 / 交互 | `nsh/updater` 检查/下载进度/安装并重启/退出时安装 + Releases 回退 + Rust 回退检查；历史页 `List` 虚拟化 + 点击回填；文件夹分析 Rust 后台流式扫描（进度轮询/取消）；图片批量另存到目录；5 套色板预设（obsidian/deep-sea/twilight/emerald-night/daylight，与 Tauri OKLCH 同源） + 自定义 accent + 旧 ID 兼容 |
| 布局 / 动效 / 性能 | 统一的专用视图配置栏 `ConfigRow`/分栏/空态双向居中/`min-h-0` 滚动链；减少动效 `motionMs()`；延迟/防抖/虚拟滚动/后台任务降低重渲染 |
| 自动化验证 | ext `cargo test --locked` **263 passed**；`nsh test` **294 passed**（Rust 263 + TSX 31）；`nsh check` 0；parity **12/12**；根 workspace 与 Tauri 前端既有门禁不回归 |
| 打包 / 发版 | `nsh package` 产出 `Qraft.exe` 81,089,024 B（77.33 MiB）与更新归档 `Qraft-0.3.8-windows-x86_64.zip` 33,853,215 B；`package-windows.mjs` 生成便携 zip 32,712,149 B（31.20 MiB）+ `latest.json`（`nsh update-manifest`）+ `latest-nsh.json` + CycloneDX 1.5 SBOM（465 组件）+ SHA256SUMS；资产校验 PASS；release workflow 传递 `RELEASE_BASE_URL` |
| 已登记边界 | 编辑器无 LSP/Monaco/Minimap/粘性滚动/括号对着色（设置项标注）；大文件只读不写回；RichEditor 与 TipTap 扩展差异；PDF/Office 既有边界；仅 Windows x64；在线更新未在已发布 Release 上端到端实测、清单未签名（未配置 `updater.publicKey`）；目录树交互留真机冒烟 |

## 10. N11 基准功能缺口补齐（2026-12-20）

> 计划与剩余边界见 `06-n11-parity-gap-plan.md`；逐项验证见 `03-verification-log.md` §11。

| 维度 | N11 落地结果 |
| --- | --- |
| 缺口审计 | 以冻结 Tauri 参考壳逐项只读复核（Explore 子代理 + 人工复核），确认 12 项用户可见缺口（P1 5 / P2 7）并全部落地；其余差异登记在 `06` §2 与 README 已登记边界 |
| 工具补齐 | 文件夹分析：`FolderScanPanel` 概览卡 + 扩展名/分类/文本指标/最大文件，`FolderSearchPanel` 分组命中，`FolderInspectPanel` SHA-256 复制 + 预览，结构化/文本切换与模式感知选择器；文本比较：逐侧打开文件、导出 `.patch`、`DiffView` 折叠未变；JSON：转义/去转义、展开嵌套、时间戳互转、剪贴板粘贴、树展开/折叠全部（`json-tools.ts` 纯函数）；正则：5 类 24 条模板库 + 「更多模板」搜索面板；颜色：`nsh/base` ColorPicker + 12 预设色块；重复行：TSV 导出（UTF-8 BOM） |
| 壳层 / 编辑器 | 全局搜索命中跳转 1 基行列（`revealEditorPosition`，状态栏同步）；Send-to 文本比较左右栏（`HandoffSide`）；编辑器二进制文件护栏（`files::looks_binary` + `ERR_BINARY_FILE` + 确认条）；编辑器 Markdown 分栏预览（`TextView`）；Markdown 保存 mtime 校验与冲突条（覆盖保存/重新载入/取消） |
| 媒体 / 剪贴板 | 图片工具与 QR「粘贴图片」按钮读取剪贴板图片（`clipboard-image.ts` 仅把 `Clipboard.readImage()` 的本地 URL 读成字节，parity 门禁白名单校验无外网地址）；QR 输入图片路径/data URI 自动切读取模式并隐藏生成格式选项 |
| 自动化验证 | ext `cargo test --locked` **264 passed**（新增 `looks_binary` 用例，修复 i18n 测试并行语言标志竞态）；`nsh test` **298 passed**（Rust 264 + TSX 34）×2；`nsh check` 0；parity **13/13**（新增 N11 项）；根 workspace fmt/clippy/test、Tauri 薄壳 fmt/clippy/check、参考壳前端 prettier/lint/typecheck 与全量 **191 files / 2222 tests** 全绿 |
| 打包 / 发版 | `nsh package --target windows`（release runner 48m46s，同机多会话构建争用）：`Qraft.exe` **81,452,032 B（77.68 MiB）**，更新归档 `Qraft-0.3.8-windows-x86_64.zip` **33,997,017 B**；`package-windows.mjs`：便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **32,847,413 B（31.33 MiB，SHA256 `5a10c72c…91dc`）**、`latest.json`（更新清单）、`latest-nsh.json`、CycloneDX 1.5 SBOM（465 组件）、`SHA256SUMS.txt`（7 资产）；`check-nsh-release-assets.mjs` PASS |
| 性能 / 冒烟 | `nsh-perf.ps1 -Rounds 3 -IdleSeconds 3`：490.5 / 325.8 / 333.9 ms → 中位 **333.9 ms**（门槛 550）；RSS 中位 **84.98 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）；**BUDGET_OK**（同机 qemu/gradle 负载 40% 下；构建刚结束负载 59% 时首测中位 853.8 ms 未达标，负载回落复测达标）。释放包真窗冒烟：`welcome` / `folder_analyzer`（样例结构化面板：3 文件 / 0 目录 / 1.7 KB + 扩展名表）/ `json_formatter`（新工具条动作按钮）窗口标题 `Qraft`，PrintWindow 截图 81,975 / 45,246 / 47,275 B 非空（仅本地忽略目录 `gui-test-screenshots/n11-*.png`，未入库） |
| 已登记边界 | 全局搜索文本模式：跨全部打开标签「全部替换」+ 100 条命中上限，不提供逐文件替换/分页加载/行内高亮；JSON：单文档 + 历史，不提供多文档标签与大数据精度告警；文本比较：单文档 + 左右打开/补丁导出/折叠未变，不提供多文档标签、同步滚动与块复制；Markdown：不落盘粘贴图片资源、不提供打印导出；图片工具以「粘贴图片」按钮读取剪贴板（未注册全局 Ctrl+V 捕获）；取色器使用 `nsh/base` ColorPicker + 预设色块替代原生 `<input type="color">` |
