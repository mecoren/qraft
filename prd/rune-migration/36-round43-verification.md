# Rune 第四十三轮验收：上游最新 dev 快照、Markdown 工作区对齐与 CPU-first 渲染回退

> 2026-12-18 · `desktop-rune` 0.3.8 · 基线 `main` @ `5aac153`（含上一轮四壳 Linear 界面重构未提交改动）
> 快照：`anomalyco/rune` `dev` @ `3132d20358bb472e16cd4ce6f7a41a72ddcb7f39`（2026-12-18 21:30 +1100；会话开始为 `78e03cdc`，收尾时上游已前进 114 个提交，遂续升到当前最新 `3132d20`；接续第 42 轮 `1482c1f`）
> 快照 `Cargo.lock` SHA-256：`961b066deeb73cb999a69833c4bbecbbdf93cf929bd321950cdd88841dab8012`
> 本包 `Cargo.lock` SHA-256：`b9d3258861a39efd888a8456c4c42deec5cc80e67bc37eae6abaaf1c245373a6`（5210 行；外部依赖图未变，`--locked` 通过）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | 快照升级到上游 `dev` 当前最新 `3132d20`（接续 `1482c1f` / 会话初 `78e03cdc`；含 `rune-host` 抽取、`rune-kit` gutter markers、Rune GPU DX12 命令池/错误上报、布局滚动容器 min-content 宽度修复、文本 wrap-cache 性能、Apple Silicon 局部重绘等提交）；工程用法参照 CodeNomad（同仓 `rune` + `rune-kit`、`rune::is_headless()` 区分无头与 GUI 路径） |
| 构建与测试 | `cargo fmt --check` 通过；`cargo clippy --all-targets -- -D warnings` 通过；`cargo test --locked` **491 passed / 0 failed / 2 ignored**（原 484 + 新增 7 项 Markdown 回归）；`fetch-rune-snapshot --check` commit/lock 一致 |
| 无头与视觉 | 修复无头验证被单实例锁吞掉 + 透明表面离屏截图全透明两个回归；**52 个 `SCENES` 场景**（含 `office` docx 样例）全部退出 0 且 PNG 非透明/非空；1200×800 / 960×640 复核 `markdown-tabs`、`markdown-preview`（Night）、`welcome`、`settings`、`editor`、`about`、`search`、`base64` |
| 性能修复 | 定位到新快照 DX12 合成路径在本机 AMD 驱动（32.0.21045）上触发 `amdxc64.dll` 后台线程 `WaitForSingleObject` 忙轮询（idle CPU ~100%，RSS ~194MB）；主窗口与 popout 改走不透明 CPU-first（`CpuFirst::Only`，不加载 D3D12/AMD 驱动模块），debug 实测 idle CPU **0%**、RSS **108MB**，release 性能见 §4 |
| 功能对齐 | Markdown 工作区补齐多文档标签、源码/分屏/预览、五套预览主题、大纲导航、统一状态栏、富文本/HTML 源码复制、安全 HTML 导出、中英示例文档、快捷键与工作区持久化；与 Tauri/GPUI 的 Markdown 工作区能力对齐 |
| 静态门禁 | `check-rune-parity --release` 23/23；`check-gpui-parity` 18/18；`three-shell-parity-report --check` 通过；`check-three-shell-external` 结构通过（外部项仍 BLOCKED） |
| 生产交付 | release **70,626,304 B（67.35 MiB）**；便携 zip **28,698,314 B（27.37 MiB ≤28）** sha256 `85c0e38c…`；NSIS Setup **21,424,771 B（20.43 MiB ≤24MB）** sha256 `DE876961…`；SBOM 525 组件；`verify-portable` 5/5；安装器契约 OK；静默安装→启动→卸载全清；性能 3 轮中位 **external 197ms / firstFrame 66.3ms / RSS 69.29MB / idle CPU 0%**（负载 100%→100% 下仍达标，详见 §4） |

## 2. 变更

### 2.1 技术栈与无头/渲染适配

- `apps/desktop-rune/scripts/fetch-rune-snapshot.sh`：`RUNE_SNAPSHOT_COMMIT` 固定为 `3132d20358bb472e16cd4ce6f7a41a72ddcb7f39`。
- `apps/desktop-rune/Cargo.toml` / `Cargo.lock`：快照注释同步、新快照依赖重解析（`Cargo.lock` 5210 行，sha256 `b9d32588…`，外部依赖图未变；特性列表保持 `default-features = false` 裁剪，移除临时 `frame-profile` 诊断特性，保留 `retained-paint` / `partial-damage` / `text-full` 等）。
- `apps/desktop-rune/src/main.rs`：无头运行（`rune::is_headless()`）跳过 `single_instance` 锁与释放，避免正在运行的 GUI 实例吞掉 `--snap/--tree/--script` 验证。
- `apps/desktop-rune/src/app.rs`：主窗口与 popout 统一使用不透明 `WindowOptions` + `.cpu_first(rune::CpuFirst::Only)`（无头同样不透明），修复透明窗口离屏输出全透明与新版 DX12 路径在 AMD 驱动上空转的问题；移除 Mica 背景与 `QRAFT_RUNE_OPAQUE` 环境开关。
- **性能诊断记录**：新快照 release 在 GPU 渲染下 `amdxc64.dll+0x14b2f0` 线程持续 100% 单核（`NtWaitForSingleObject` 忙轮询，`GetThreadTimes` 2s 采样 1.95s；主线程仅 ~0.38s，帧日志 5s 内仅 3 帧，闲置空转），旧发行包同机 idle CPU 0.78%；`RUNE_CPU_FIRST=off` / 透明/不透明 GPU / 切换等待对象策略均复现，`QRAFT_RUNE_OPAQUE`/无 GPU 特性的旧包不复现；改走 `CpuFirst::Only` 后 `amdxc64.dll`/`d3d12.dll` 均不加载、idle CPU 0%。

### 2.2 Markdown 工作区（对齐 Tauri/GPUI）

- **多文档标签**：新建/切换/固定置顶/内联重命名/关闭按钮/中键关闭/右键菜单（激活、固定、重命名、关闭）/脏标签三选确认（取消·不保存·保存并关闭）/固定标签二选确认；移除最后标签后自动补空白草稿；关闭窗口时先保存全部有路径脏标签，再为未命名草稿逐个弹出另存为。
- **视图与主题**：源码 / 分屏 / 预览三视图（`SegmentedControl`）；五套预览主题（Qraft 跟随应用 / GitHub / Newsprint / Pixyll / Night），通过独立 `Kit` 覆盖预览色板与代码块/引用/表格语义色；预览容器使用主题背景并自适应。
- **大纲与状态栏**：围栏感知的 ATX 标题扫描（跳过 ```/~~~ 围栏代码块）、层级缩进、点击定位源码光标并高亮当前章节、可折叠大纲面板与显隐开关（持久化）；统一状态栏显示行列或当前章节、选区统计、字数/行数/阅读时间、UTF-8 与字节大小。
- **源码编辑器**：从 `TextArea` 迁至 rune-kit `CodeEditor`（语法高亮、自动换行、自动缩进/括号配对、内部滚动、固定视口高度），修复长文撑破分栏卡片并重叠底部提示/状态栏的真实布局缺陷；接入 `Ctrl+B` / `Ctrl+Alt+1/2`。
- **复制与导出**：预览区提供复制源码、复制富文本（`rune::ClipboardContent::with_html` + 去标签纯文本）、复制 HTML 源码；导出独立 HTML 与富文本复制统一先经白名单内联 HTML 转换再渲染，避免导出未过滤的原始标签。
- **持久化与隔离**：工作区写入本壳 `prefs.json#markdownWorkspace`（`viewMode`/`theme`/`outlineOpen`/`outlineListOpen`/`docs`/`activeDocId`，camelCase，旧 prefs 缺省回退），800ms 节流自动保存；无头场景只读不写盘；不触碰 Tauri/GPUI 数据目录。
- **快捷键与标题栏**：`Ctrl+N` 新建、`Ctrl+W` 关闭当前标签、`Ctrl+Tab` / `Ctrl+Shift+Tab` 循环切换、`Ctrl+Shift+S` 全部保存；`Ctrl+S`/`Ctrl+O` 等沿用；标题栏「文件」菜单「关闭文档」改为请求关闭当前标签。
- **布局修复**：Markdown 工具条固定为两行（格式/文件动作 + 路径脏标 / 视图分段·主题下拉·大纲开关），避免 1200 宽下大纲按钮孤行；大纲列表滚动容器 `.child` / `.scroll_bar` 顺序修正，修复列表项沉底不可见；源码区固定视口高度随窗口及重命名/关闭确认/错误条动态收缩。
- **场景与测试**：新增 `markdown-tabs`、`markdown-preview` 无头场景；`SCENES` 内 Markdown 场景统一重置单标签，避免受本机持久化工作区影响。

### 2.3 测试（484 → 491）

- `tools::documents::tests`：`markdown_tabs_create_switch_pin_and_close`、`markdown_open_reuses_same_path_and_saves_before_close`、`markdown_outline_title_and_stats`、`markdown_workspace_hydrates_and_persists`、`markdown_html_fragment_drops_scripts`。
- `app_tests`：`markdown_workspace_tabs_outline_and_modes_render`、`markdown_workspace_keyboard_shortcuts`。
- `prefs::tests::new_prefs_fields_default_for_old_files` 增加 `markdown_workspace` 旧文件默认值断言。

## 3. 复现

```bash
cd apps/desktop-rune
bash scripts/check.sh                       # fmt --check + clippy -D warnings + test（491 passed / 2 ignored）
bash scripts/fetch-rune-snapshot.sh --check # commit 3132d20 + lock 指纹
cargo test --locked every_tool_opens_and_renders
QRAFT_RUNE_DATA_DIR=<isolated> ./target/debug/qraft-rune.exe --snap out.png --scene markdown-tabs --frames 2
cd ../.. && node scripts/check-rune-parity.mjs --release
node scripts/check-gpui-parity.mjs
node scripts/three-shell-parity-report.mjs --check
node scripts/gen-gpui-i18n.mjs --check
```

## 4. 交付与性能验证

### 4.1 构建、打包与安装校验

- release 构建：`cargo build --release --locked --no-default-features` 退出 0；`qraft-rune.exe` **70,626,304 B（67.35 MiB）**，sha256 `a3ee298f6956569fb70187dbc11aef7cb10da1af4bd1225d67790ed30bd71c43`（fat LTO，约 33 分钟）。
- 便携包：`node scripts/package.mjs` → `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **28,698,314 B（27.37 MiB ≤ 28 MiB）**，sha256 `85c0e38ca7aad77c9a3f92845d7fdd920e3dd231b8935ce8d6de165ea502d4a1`；`verify-portable.mjs` **5/5 OK**（SHA256、4/4 条目、FileVersion 0.3.8、VERSION.txt 元数据、SBOM 525 组件）。
- NSIS 安装器：`package-installer.ps1 -Version 0.3.8 -Arch Amd64 -Makensis <NSIS 3.10>` 退出 0 → `dist/Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe` **21,424,771 B（20.43 MiB ≤ 24MB 门禁）**，sha256 `de876961c9aebf7baa7b2d8897ff993abb51b259ac51e7ff8539dc03af5c75ff`；`check-rune-installer.mjs` OK（扩展名 40 / ProgID `Qraft.Rune` / exe `qraft-rune.exe`）。
- 静默安装 smoke：`Setup.exe /S /D=...` exit 0 → 安装目录含 `qraft-rune.exe`/`uninstall.exe`；安装版启动窗口标题 `Qraft`（hwnd 非零）→ 关闭 → `uninstall.exe /S` exit 0，安装目录已删除且 `HKCU\Software\cn.wait.qraft.rune` 不存在。
- SBOM：`dist/qraft-rune-sbom.cdx.json` 170,990 B，CycloneDX 1.5，**525 组件**，serial `urn:uuid:895647dc-17c3-5fc0-ad10-b1deadb6f072`。

### 4.2 性能采样（`scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`）

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 系统负载 before→after |
| --- | ---: | ---: | ---: | ---: | --- |
| A（打包前，`rune-perf-round43.json` 初测） | 91 / 151 / 236（中位 **151**） | 55.6 / 59.6 / 62.6（中位 **59.6**） | 68.89 / 69.30 / 69.32（中位 **69.3**） | 0 / 0 / 0 | 91% → 26% |
| B（打包后终测，`dist/rune-perf-round43.json`） | 141 / 197 / 337（中位 **197**） | 56.4 / 66.3 / 83.2（中位 **66.3**） | 68.82 / 69.29 / 69.59（中位 **69.29**） | 0 / 0 / 0 | 100% → 100% |

三项门禁（firstFrame ≤550ms / RSS ≤100MB / idle CPU ≤1%）均满足；进程数恒 1。两次采样期间同机存在其它后台编译/负载（LoadPercentage 最高 100%），**不伪造空载定稿**：读数如实标注为「负载波动下仍达标」，待真正空载窗口可复跑 `scripts/three-shell-perf.ps1 -Shell rune`。
同机旧发行包（Dec 16 快照 `82bf8554`）对照 idle CPU 0.78%，新快照 GPU 路径 idle CPU 96–100%；CPU-first 回退后 Debug 0%/108MB、Release 0%/69.3MB，且不加载 `amdxc64.dll`/`d3d12.dll`。

### 4.3 发布版真实窗口与功能验证

- 真实窗口（release，`QRAFT_RUNE_DATA_DIR` 隔离）启动标题 `Qraft`、窗口 1214×807；以 `.md` 文件路径启动进入 Markdown 工作区（首次示例脏标签 + 打开的文件标签、大纲「Live Markdown Check」、分屏预览），截图本地核对后不入库；空闲 10s CPU 0%、RSS 69MB，模块列表无 `amdxc64.dll`/`d3d12.dll`。
- 单实例：主实例窗口标题 `Qraft`；第二实例 169ms 内以 exit 0 退出，主实例保持运行。
- 真实窗口/无头边界：debug 无头 52 个 `SCENES` 场景（含 office docx 样例）全部退出 0、PNG 非透明（每场景 100–576KB）；`check.sh` 两次均 491 passed / 2 ignored；`every_tool_opens_and_renders` 连跑两次 1 passed / 0 failed；`check-rune-parity --release` 23/23、GPUI 18/18、three-shell 报告通过、i18n 2342 keys、快照校验 3132d20 + lock sha 一致。

## 5. 边界（如实登记）

- 窗口材质：为避免新版 rune DX12 合成路径在 AMD 驱动（32.0.21045）上触发后台线程空转，主窗口与 popout 使用不透明 CPU-first 表面（`CpuFirst::Only`），Windows 11 Mica 透明材质暂不启用；界面以不透明主题表面呈现，与无头快照一致。
- 编辑器 Minimap / 吸顶滚动 / 缩进参考线：上游 `rune-kit` `CodeEditor` 无对应绘制/滚动钩子，本轮不做伪造开关，维持既有书面边界（`docs/three-shell-delivery-status.md` P1-3）。
- Markdown WYSIWYG 与完整 HTML 渲染（CAP-04）、Office 版式还原（CAP-03）、编辑器 LSP 语义补全（CAP-01g）维持非目标/降级。
- PDF 签名域只读；标注写盘后不可再编辑；无 pdf.js 级 CMap/CJK 字体资产。
- 仅发布 Windows x64；Authenticode/公证、NVDA/IME 真机、macOS/Linux 实机维持外部阻塞 (`BLOCKED`)。
- 性能采样受同机其它构建进程负载影响时如实记录负载与 PARTIAL 条件，不伪造空载定稿。
