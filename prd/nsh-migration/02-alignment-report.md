# 02 · desktop-nsh 对齐报告（功能 / 界面 / 工艺 / 发版）

> 基线：Qraft `0.3.8`（`main`）· 第四壳 `apps/desktop-nsh`
> （**nsh 0.10.1 CLI / nsh-core 0.10.1 / nsh-base 0.10.1 Kit**；TSX 界面 + Rust nshm `ext/qraft-native`）
> 参考：布局/信息架构以 Qraft Tauri / GPUI 为真相源；组件工艺、动效、运行时质量以现有
> Linear 设计语言与 Argus 节拍为基准；功能清单逐项对照 GPUI / Tauri。
> 生成/复跑：`node scripts/check-nsh-parity.mjs`、ext `cargo test`、`nsh check`、`nsh test`、
> `nsh package`、`scripts/nsh-perf.ps1`。

## 1. 自动校验结论

```text
node scripts/check-nsh-parity.mjs           # 10/10 PASS（nsh 0.10.1 CLI + TSX 混合）
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check                        # exit 0
cargo clippy --all-targets -- -D warnings   # exit 0
cargo test --locked                         # 219 passed（含 46 工具样例冒烟）
cd apps/desktop-nsh
nsh check                                   # 0 type errors
nsh test                                    # 228 passed（Rust 219 + TSX 9，独立进程引擎）
nsh build --release                         # bundle 字节码
nsh package --target windows --out .nsh/out # Qraft/Qraft.exe + nsh/（release runner 见 03 日志）
```

## 2. 框架与约束

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 最新 nsh / nsh Kit | `nsh 0.10.1 (b799cb0)` CLI；`nsh-core 0.10.1`；`nsh-base`（TSX 侧 `Editor`/`highlight`/`math`）；`nsh.lock` 锁定路径 nshm | `nsh.json`（`"nsh": ">=0.10.1"`、`features: editor/highlight/math`）、ext `Cargo.toml`、`nsh.lock` |
| 写作方式 | 界面/交互/状态/工作区全部 TSX（`App.tsx` + `src/` 21 个 `.tsx`/`.ts` 模块，共 22 个源文件）；重计算与系统能力在 Rust nshm `ext/qraft-native`（16 个 `.rs`） | `check-nsh-parity` 第 4 项 |
| 无其它 UI 框架/组件库 | TSX 仅导入 `nsh`、`nsh/*`、`qraft-native` 与相对模块；无 React/Tauri/GPUI/egui/iced/Slint/miuix/electron | `check-nsh-parity.mjs` 依赖扫描 |
| 共享逻辑单一源 | ext `#[path]` 只读复用 GPUI/Rune 纯逻辑（`logic.rs`）与 GPUI `prefs.rs` | `ext/qraft-native/src/logic.rs` |
| 独立 workspace | ext crate 自带 `[workspace]`；不拖慢根 workspace / 其它壳构建 | `ext/qraft-native/Cargo.toml` |
| 数据库/引擎复用 | `qraft-core`（10 后端工具）+ `qraft-runtime`（路径/配置/历史） | `cargo test` 46 工具冒烟 |
| 本地优先 | 唯一出网：更新检查 `latest.json` 白名单（Rust `store.rs`）；TSX 无 fetch/WebSocket；无遥测 | `check-nsh-parity` 第 7 项 |
| 目录单一源 | 48 条（46 工具 + 2 特殊页），`#[path]` 复用 GPUI 生成物，经 `Qraft.bootstrap()` 下发 TSX | `ext/.../catalog.rs`、`src/catalog.ts` |
| 双语 | GPUI 2342 键中英表 + nsh 补充文案 436 条（`EXTRA`）与 5 条 `EXTRA_KEYS`；TSX `t()/tFmt()` 与 Rust `tr()` 全命中 | `check-nsh-parity` 第 5 项 |
| 0.10 能力 | TSX 直接使用 `nsh/base`：`Editor`（高亮/查找替换）、`TextView`（Markdown/KaTeX）、`ResizablePanelGroup`、`Switch`、`Input`；`nsh/desktop`：自定义标题栏窗口拖拽、`Window.open` popout、`Application` 单实例/打开文件；`onFileDrop` 拖放 | `src/shell.tsx`、`src/workspaces/*` |

## 3. 界面与交互（Linear 设计语言 + Qraft 布局）

| 维度 | 规格 | TSX 落地 | 状态 |
| --- | --- | --- | --- |
| 窗口 | 默认 1200×800；最小 720×480；隐藏系统标题栏 32 px | `nsh.json` `window` + `currentWindow()` + `desktop={{ windowDrag: true }}` + `titleBar()` 区域 | 已对齐 |
| 标题栏 | 32 px；品牌 + 居中浮层/工具名 + 原生窗控 | 品牌 Logo/Qraft、居中动态标题、Windows 原生 caption buttons | 已对齐 |
| 侧栏 | 224 / 56 px；52 px 顶栏；所有工具/编辑器/收藏/8 分类/底部三项 | 展开 + 折叠 rail；<760 px 自动 rail；搜索过滤；分类展开持久化 | 已对齐 |
| 欢迎页 | Hero + 4 统计 + 最近/收藏 + 分类行网格 + 反馈栏 | 响应式 1–4 列行布局（28 px 图标盒 + 15 px 名称 + 14 px 单行副标题），宽 220+ | 已对齐 |
| 工具页 | 配置栏（96 px caption 微标签）+ 左右分栏 + 空态/样例/文件选择/保存结果/图片预览 | TSX 通用面板：`ResizablePanelGroup`、`Input` 多行、`Segmented` 风格分段/toggle、预览区、状态 | 已对齐 |
| 文本编辑器 | 多标签 + 打开编辑器列表 + 语法高亮 + 查找替换 + 持久化 | `nsh/base` Editor + 侧栏（可拖拽 140–360）+ 查找替换条 + 脏关闭三选 + `editor-workspace.json` 合并写回 | 已对齐（无 LSP/Minimap） |
| Markdown | 多标签 + 大纲 + 5 主题 + 源码/分屏/预览 + Mermaid/KaTeX + 导出 | `nsh/base` TextView + Editor；Rust `mermaid-svg`/`html`；模版化主题；同 key 持久化（800 ms 节流） | 已对齐（非 WYSIWYG） |
| PDF | 多标签 + 页面渲染 + 缩放 + 表单 + 标注 + 提取/合并/导出 | hayro 后台栅格化 + PNG data URI 缓存（48 页）；50–300% 缩放/适合宽度；AcroForm/叠加标注/页面操作 | 已对齐（单页翻转查看） |
| Office | 多标签 + docx 段落编辑 + xlsx 单元格编辑/导出 + pptx 大纲 | Rust `calamine`/`office_edit`/`office_export` 解析与写回；TSX 网格/段落/大纲视图 | 已对齐（不还原版式） |
| 文件交互 | 打开/保存对话框 + 拖放 + 文件关联 + popout | 根视图 `onFileDrop`；Rust `pick_paths`/`pick_save_path`；HKCU 40 扩展名关联 + NSIS 对称注册；`Window.open` popout | 已对齐 |
| 主题 | Linear 亮 / 暗两套令牌（旧 7 色板 ID 兼容）；跟随系统/亮/暗 | `theme.json` + `setTheme`（light/dark 全 token）+ `setColorScheme`；运行时跟随系统外观 | 已对齐 |
| 动效 | 83/167/250/200 ms；hover/press 即时反馈；减少动效 | `motionMs()` 联动「减少动效」开关（0 ms）；过渡 167 ms、Toast 5 s、侧栏 167 ms | 已对齐 |
| 浮层 | 命令面板、全局搜索、设置 880×600、关于、扩展、历史、更新、Toast | 全部 TSX 实现；Esc 关闭、↑↓ 选择、Enter 确认；Toast 5 s 自动消失 | 已对齐（新增面板 ↑↓/Enter） |
| 设置 | 主题/字体/常规/关于 4 分节 + 语言 + 字体族 + 减少动效 + 文件关联 | TSX 设置弹窗；字体族写入主题 token；路径展示/清空历史/检查更新/文件关联注册撤销 | 已对齐（界面缩放跟随 Linear 固定尺度） |
| 状态持久化 | prefs + config tool_prefs + editor workspace | `prefs.json` ↔ `shell_ui`、`markdown_preview_docs_v1`/`markdown_editor_ui_v1`、`editor-workspace.json` 合并写回 | 已对齐 |
| 窗态 | `.window-state.json` 共享格式 | 尺寸/位置/最大化还原（屏幕夹取、系统缩放换算）+ `boundsChange`/`modeChange` 250 ms 节流保存 + `quit`/`closePress` 兜底 | 已对齐 |
| 无障碍 | role/label/开关状态 | `Button`/`Switch`/输入/侧栏行/图标按钮带 `accessibilityLabel`；NVDA 真机未测 | 基础对齐 |

## 4. 功能覆盖（46 工具 + 2 页）

与 GPUI / Tauri 目录 `toolId` 100% 一致（48 条）；ext Rust 测试 `all_46_tools_pass_smoke_samples`
逐工具执行样例 46/46 PASS。后端 10 项直连 `qraft-core`。4 个文档工具具备专用 TSX 工作区，
其余 42 项共享通用面板：

| 类别 | 工具 | nsh 实现 | 深度/边界 |
| --- | --- | --- | --- |
| 编解码 | Base64 / JWT / HTML / GZip / Basic Auth / 证书解码 / 公钥解析 | 后端 + 纯逻辑（PEM/DER 解析 + 指纹） | 证书不做签名链校验（与 GPUI 同口径） |
| 测试 | 正则 / XML-XSD | 后端 regex；`xsd-schema` 纯 Rust 校验 | 支持良构 + XSD 1.1 |
| 格式化 | JSON / TOML / SQL / XML / YAML / 文本处理 | 后端 JSON/TOML；其余共享 `sql_fmt`/`xml_fmt`/`yaml_fmt`/Rune `text_ops` | 文本处理含 30 项转换 + 统计 |
| 生成器 | 哈希 / UUID / ULID / NanoID / 密码 / Lorem / HMAC / OTP / AES / 二维码 / 视频转 GIF | 后端哈希/UUID；其余纯逻辑；媒体解码 Media Foundation + 内置 GIF 编码 | 二维码生成 SVG / 读取 PNG Base64 |
| 图像 | 色盲模拟 / 格式转换 / PNG 压缩 / 元数据 | `image` + `oxipng` + 图片预览（转换/压缩/色盲）+ 文件选择/拖放 | 预览按内容哈希缓存 data URI |
| 文本/编辑器 | 文本比较 / Markdown / 列表比对 / 重复行 / 文件夹分析 / 文本编辑器 | Markdown 与文本编辑器为专用 TSX 工作区；其余共享纯逻辑 + 后端分析 | 编辑器无 LSP/Minimap |
| 文档 | PDF / Office | PDF 与 Office 为专用 TSX 工作区（渲染/表单/标注/编辑/导出） | 见 §4.1 |
| 转换器 | Cron / IPv4 子网 / JSON↔CSV / IP 解析 / 时间戳 / 进制 / JSON 表格 / 颜色 | 后端时间戳/颜色；其余纯逻辑 | IP 解析为本地 IPv4 子网计算，无在线归属地/IPv6 |
| 特殊页 | 扩展 / 设置 / 历史 / 关于 / 更新 | 内置扩展清单、4 分节设置、历史列表/清空、关于、更新弹窗 | 历史同步读取最近 200 条 |

### 4.1 与 GPUI / Tauri 的已登记能力边界（缺位即登记，不冒充）

1. **编辑器**：`nsh/base` Editor 提供语法高亮、折叠、多光标、查找替换、软换行与
   `editor-workspace.json` 持久化；无 Tauri 的 LSP 语义补全 / Monaco / Minimap。
2. **Markdown**：TextView 原生预览支持 CommonMark/GFM 表格、任务列表、脚注、KaTeX
   （`nsh.json features` 的 `math`）、Mermaid 围栏 → 内联 SVG；非 WYSIWYG 富文本编辑，无 Tab 右键菜单。
3. **PDF**：hayro 页面位图 + 缩放/翻页，AcroForm 读写不重建外观流、标注为增量内容流；
   单页翻转查看，未做 GPUI 的连续多页虚拟化；上限 100MB。
4. **Office**：docx 段落文本写回（保留段落/首个 run 样式）、xlsx 单元格编辑与最小
   OOXML 导出、pptx 大纲；不还原版式、不改 docx 表格结构。
5. **图像/媒体**：通用面板提供图片预览（转换/压缩/色盲/元数据读取）；视频转 GIF 依赖
   Windows Media Foundation，支持 GIF 重编码。
6. **文件关联/多窗口**：消费 `[file]` / `--open`（首次启动与 `secondInstance`），HKCU OpenWith
   （40 扩展名，可撤销），NSIS 安装器对称注册；工具支持 popout 独立窗口（`Window.open`，共享全局信号）。
7. **自动更新**：仅 `latest.json` 版本检查与更新弹窗（打开 Releases 页），不做下载、验签、静默安装。
8. **平台**：仅 Windows x64（GTK/AppKit 后端未在本机验收）。
9. **可访问性**：role/label 基础接线；未做 NVDA/IME 真机清单。

## 5. 发版流程对齐

| 环节 | GPUI/Tauri 标准 | nsh 落地 | 状态 |
| --- | --- | --- | --- |
| 版本单一来源 | package.json → 6 处 | 7 处（含 `apps/desktop-nsh/nsh.json`）；bump / verify-release-tag | 已对齐 |
| CI | fmt/clippy/test + 静态门禁 | `ci-nsh.yml`：nsh 0.10.1 + parity + ext fmt/clippy/test + `nsh check` + `nsh test` + `nsh build --release` | 已对齐 |
| 打包 | 便携归档 + NSIS + SHA256 + manifest | `nsh package --target windows` + `package-windows.mjs` + `package-nsh-installer.ps1` + `nsh-installer.nsi`（目录包 + 40 扩展名关联） | 已对齐 |
| 发布流水线 | tag 门禁 → 矩阵构建 → 资产校验 → Release | `release-nsh.yml`（tag 审计 → Windows ext release 测试 + nsh check/test + nsh package + 打包 + 校验 → publish） | 已对齐 |
| 灰度/回滚 | rc soak + 资产级回滚 | `01-release-process.md` §5–§7 | 已对齐 |
| 定期对标 | 每周 parity 报告 | `check-nsh-parity.mjs` 纳入 CI | 已接线 |

## 6. 性能与资源

`03-verification-log.md` 记录 release 包启动 / RSS / 空闲 CPU 读数：release 打包
`Qraft.exe` 71,123,968 B / 便携 zip 28,846,485 B，3 轮中位启动 **472 ms**、RSS **80.90 MB**、
空闲 CPU **0%**（`BUDGET_OK`）。结构上：
工具执行在 Tokio 阻塞线程 / `qraft-core` 执行器；PDF 栅格化走阻塞线程 + PNG data URI 缓存
（上限 48 页）；Markdown Mermaid 结果按源码哈希缓存（16 条）；图片预览按内容哈希缓存；
编辑器/Markdown 持久化 800 ms 节流；主题 `setTheme` 仅在字体变更时调用、外观跟随
`setColorScheme` 原生切换（不在每次状态变更重建）；列表使用 `Each` 键控更新，
欢迎页/侧栏/工具栏按信号粒度刷新。

## 7. 结论

- **框架/目录/发版**：nsh 0.10.1 + nsh Kit 为唯一 UI 栈，界面全面 TSX 化、重计算驻 Rust nshm；
  46 工具目录覆盖并可执行（Rust 与 TSX 无头测试双覆盖），7 处版本同步、CI/打包/发布/回滚与
  GPUI/Tauri 同构。
- **界面/交互**：Qraft Linear 设计语言与布局对齐；4 个专用 TSX 工作区、通用工具面板、文件
  拖放/对话框/文件关联/popout/更新弹窗/主题/双语齐全。
- **功能深度**：§4.1 登记项保持边界，未宣称完全等价。
