# 03 · desktop-nsh 验证日志

> 版本 `0.3.8` · 分支合并顺序 `N0 → N1 → N2 → N3+N4 → N5 → N6`（每步 `--no-ff` 回 `main`）。
> 本日志只记录可复跑的验证命令与实测读数；截图留在本地 `gui-test-screenshots/`（已忽略）。

## 1. N0 基线

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` / `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test` | 21 passed |
| `cargo build` + 启动 3s | 进程存活 |
| `--smoke` | `ok=true version=0.3.8 catalog=48 tools=46 backend=10` |
| `--list-tools` | 46 行 |

## 2. N1 壳层

| 检查 | 结果 |
| --- | --- |
| `cargo test` | 35 passed |
| 视觉走查（本地截图） | welcome / settings / palette / about / tool 五路由；修复 175% DPI 下列表被 1.75 倍放大与浮层偏移，根视口按 `window()/pixel_ratio` 约束 |
| 关键几何 | 标题栏 32、侧栏 224/56、KPI 4 列（宽 ≥1024）、工具卡 4 列（1200 逻辑宽） |

## 3. N2 工具引擎

| 检查 | 结果 |
| --- | --- |
| `cargo test` | 186 passed |
| `cargo clippy --all-targets -- -D warnings` | 0 |
| `--smoke-tools` | 45/46 PASS（video_to_gif 待样例，N3 关闭） |
| UI 样例执行（`QRAFT_NSH_SAMPLE=1`） | Base64 → `UXJhZnQ=`；JSON 美化；密码生成器输出；状态耗时 / 复制按钮渲染 |

## 4. N3+N4 全工具与平台

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked` | 199 passed |
| `--smoke-tools` ×2 | `TOTAL 46 PASS 46 FAIL 0`（两轮均退出 0） |
| 深色 + en-US（隔离 prefs） | 设置 4 分节、7 主题卡片、英文侧栏/工具名、Obsidian 选中正常 |
| 窗口态还原 | 写入 1400×800 物理后启动，客户端 1400×840（高度按 480 逻辑点下限夹取） |
| 单实例 | 第二实例 `HasExited=True`，仅保留 1 个进程 |
| 更新源 | `curl latest.json` HTTP 200（version 0.3.8） |
| 偏好持久化 | `prefs.json` 复用 GPUI `PrefsStore`；`config.json.tool_prefs.nsh_ui` 保存 accent/animations；写入保留其它字段 |

## 5. N5 发版链路

| 检查 | 结果 |
| --- | --- |
| `node scripts/check-nsh-parity.mjs` | 9/9 PASS |
| `node scripts/verify-release-tag.mjs v0.3.8 --skip-git` | ✓ 7 处版本一致，双更新日志齐全 |
| `node scripts/check-gpui-parity.mjs` | 18/18（未破坏既有壳门禁） |
| `package-nsh-installer.ps1 -DryRun` | 参数契约通过（本机无 makensis，安装器在 CI 构建） |
| 工作流 YAML | `ci-nsh.yml`（1 job）/ `release-nsh.yml`（audit/build-windows/publish）解析通过 |

## 6. N6 最终验证

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` / `cargo clippy --all-targets -- -D warnings` | 通过（199 tests 对应源码） |
| `cargo test --locked` | **199 passed / 0 failed** |
| `cargo build --release --locked` | 通过（首轮 19m22s；增量重建 6m59s）；exe **33,340,416 B（31.80 MiB）** |
| release `--smoke` | `ok=true version=0.3.8 catalog=48 tools=46 backend=10` |
| release `--smoke-tools` ×2 | `TOTAL 46 PASS 46 FAIL 0` ×2，退出码 0 |
| 便携打包 | `Qraft-NSH-0.3.8-Windows-x64.zip` **13,323,417 B（12.71 MiB）**；exe 33,340,416 B；manifest + SHA256SUMS 生成 |
| `check-nsh-release-assets.mjs --dir dist/nsh` | PASS（exe/zip/manifest 哈希与尺寸一致） |
| `package-nsh-installer.ps1 -DryRun` | 参数契约通过；本机无 makensis，NSIS 安装器由 release workflow 构建（未签名） |
| `scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3` | 启动中位 **1392.7 ms**（1319.5–1602.3，采样时系统负载 100%，含 ZCode 等外部进程）；RSS 中位 **73.29 MB**（72.91–73.55）；空闲 CPU 中位 **0.043%**（0–0.087）；`BUDGET_FAIL: startup`（仅启动阈值未达，记 PARTIAL 受外部负载影响） |
| `node scripts/check-nsh-parity.mjs` | **9/9 PASS**（zh/en 2342 键 + EXTRA 314 + EXTRA_KEYS 5） |
| `node scripts/verify-release-tag.mjs v0.3.8 --skip-git` | ✓ 7 处版本一致，双更新日志齐全 |
| `node scripts/check-gpui-parity.mjs` | **18/18**（既有双壳门禁未回归） |
| 根 workspace `cargo fmt --all -- --check` | 通过 |
| 根 workspace `cargo clippy --workspace --all-targets -- -D warnings` | 通过 |
| 根 workspace `cargo test --workspace --locked` | 退出 0 |
| 前端 `pnpm exec prettier --check "src/**/*.{ts,tsx,css}"` | 通过 |
| 前端 `pnpm lint` / `pnpm typecheck` | 退出 0（159 条既有 warning，0 error） |
| 前端 `pnpm test`（全量） | **191 files / 2222 tests passed**，退出 0 |
| 工作流 YAML | `ci-nsh.yml`（nsh-windows）/ `release-nsh.yml`（audit/build-windows/publish）解析通过 |

### 6.1 边界说明

- 启动 550 ms 预算在本次 100% 外部负载采样下未达标（RSS/CPU 达标）；与
  `docs/performance-baseline.md` 的三壳复测一致，先记 PARTIAL，不在受污染采样上
  调整预算门禁；空载窗口可复跑 `scripts/nsh-perf.ps1 -Rounds 3 -Enforce`。
- NSIS 安装器未在本机生成（缺 makensis）；workflow 在 windows-latest 安装 NSIS 后
  生成并追加 SHA256，本地已用 `-DryRun` 校验参数契约。
- 截图仅保存在本地忽略目录 `apps/desktop-nsh/gui-test-screenshots/`，未入库。

## 7. N7（nsh 0.10 升级与工作区补齐，2026-12-17）

| 检查 | 结果 |
| --- | --- |
| 依赖升级 | `nsh-core / nsh-base / nsh-platform-windows / nsh-testing 0.10.0`（crates.io 最新，2026-12-16 发布）；`nsh-base` 启用 `editor`/`highlight`/`math`；新增 `hayro 0.10`、`mermaid-svg 0.8`；移除未使用 `chrono-tz`/`toml` |
| `cargo fmt -- --check` | 通过（先 `cargo fmt` 后校验） |
| `cargo clippy --all-targets --locked -- -D warnings` | 退出 0（仅既有 MSRV 提示） |
| `cargo test --locked` | **236 passed / 0 failed**（新增：4 工作区 13 项、文件路由 3 项、图片预览 1 项、Mermaid 转换 1 项、编辑器工作区 JSON 1 项） |
| `node scripts/check-nsh-parity.mjs` | **10/10 PASS**（新增 0.10 工作区/能力接线 + 安装器 40 扩展名检查） |
| `--smoke` | `ok=true version=0.3.8 catalog=48 tools=46 backend=10` |
| `--smoke-tools` | `TOTAL 46 PASS 46 FAIL 0`（release 两轮读数见交付段） |
| 真实窗口走查（debug，隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.nsh.verify` + `QRAFT_NSH_PREFS/CONFIG`） | 打开 `sample.md`：标签/大纲/源码高亮/预览表格引用/Mermaid SVG 正常；打开 `sample.pdf`：hayro 渲染出 “Qraft PDF sample”（修复后台渲染任务随渲染 owner 取消的问题，改由 120 ms interval tick 启动 Tokio 阻塞任务）；打开 `sample.docx`：段落编辑界面正常；打开 `sample.txt`：打开编辑器侧栏 + 语法高亮 + 状态栏正常；`settings`、`welcome`、`update`（在线拉取 `latest.json` 显示当前已是最新版本）正常；popout 验证出现双窗口 `Qraft` + `Base64 转换器 · Qraft` |
| 渲染/解析单元覆盖 | 样例 PDF → PNG → RGBA 非零像素；PDF 缩放/适合宽度/标注类型；Office 单元格地址/格式拒绝；Markdown 大纲/统计/Mermaid 转 SVG；图片 data URI 解码；文件扩展名路由/接受判断 |

### 7.1 交付验证（release，2026-12-17）

| 检查 | 结果 |
| --- | --- |
| `cargo build --release --locked` | 通过（17m11s）；exe **51,837,952 B（49.43 MiB）** |
| release `--smoke` | `ok=true version=0.3.8 catalog=48 tools=46 backend=10` |
| release `--smoke-tools` ×2 | `TOTAL 46 PASS 46 FAIL 0` ×2，退出码 0 |
| 便携打包 `package-windows.mjs --skip-build` | zip **21,121,548 B（20.14 MiB）**，manifest + SHA256（`555f2104…`）生成；`check-nsh-release-assets.mjs` PASS |
| `scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3` | 启动中位 **454.4 ms**（门槛 550）、稳态 RSS 中位 **76.53 MB**（门槛 100）、空闲 CPU 中位 **0%**（门槛 1%）；**BUDGET_OK**（退出码 0） |
| release 真实窗口（隔离 identifier/prefs/config） | Markdown（源码高亮/大纲/预览）与 PDF（页面渲染）截图核对通过，布局与 debug 一致；popout 双窗口 `Qraft` + `Base64 转换器 · Qraft` |
| 根 workspace | `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过；`cargo test --workspace --locked` 退出 0 |
| Tauri 薄壳 | `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo check --locked` 通过 |
| 前端 | `prettier --check "src/**/*.{ts,tsx,css}"` 通过；`tsc --noEmit` 通过；`eslint .` 0 errors（159 既有 warnings）；`pnpm test`（全量）**191 files / 2222 tests passed** |
| 静态门禁 | `check-nsh-parity` **10/10**；`verify-release-tag.mjs v0.3.8 --skip-git` 通过；`package-nsh-installer.ps1 -DryRun` 契约通过（本机无 makensis，NSIS 由 CI 构建） |
| 截图 | 仅保存在本地忽略目录 `apps/desktop-nsh/gui-test-screenshots/`（n7-*），未入库 |


## 8. N8（全面 TSX 化 + nsh 0.10.1，2026-12-18）

| 检查 | 结果 |
| --- | --- |
| 最新版本 | CLI `nsh 0.10.1 (b799cb0)`（`cargo install nsh-cli --version 0.10.1 --locked`）；crates.io `nsh-core/nsh-base/nsh-platform-windows/nsh-testing 0.10.1`（2026-12-18 发布）；`nsh.json` `"nsh": ">=0.10.1"`、`features: ["editor","highlight","math"]` |
| TSX 混合结构 | `App.tsx` + `src/`（21 个 TS/TSX：api/catalog/i18n/theme/tokens/icons/ui/shell/sidebar/welcome/overlays/pages/tool-session/tool-view/workspace-chrome/routing/state + workspaces/editor·markdown·pdf·office，共 22 个源文件）；Rust nshm `ext/qraft-native`（16 个 `.rs`，nsh-core 0.10.1 + qraft-core/runtime）；`nsh.lock` 记录路径 nshm |
| ext `cargo fmt -- --check` | 通过（先 `cargo fmt`） |
| ext `cargo clippy --all-targets -- -D warnings` | 退出 0（仅既有 MSRV 提示） |
| ext `cargo test --locked` | **219 passed / 0 failed**（含 `all_46_tools_pass_smoke_samples` 46/46、PDF open/render/save、Office docx、Markdown Mermaid/HTML、偏好契约） |
| `nsh check` | ✓ No type errors in .（ext crate check + tsc） |
| `nsh test` | **228 passed / 0 failed**（Rust 219 + TSX 9：欢迎页/命令面板·样例·历史/侧栏分类/设置语言主题/Markdown/编辑器/PDF drop/Office drop/扩展与关于；独立隔离数据目录） |
| `node scripts/check-nsh-parity.mjs` | **10/10 PASS**（重写为 TSX 混合版：nsh 0.10.1 CLI+ext crate、仅 nsh* 导入、TSX/Rust key 全命中、工作区/拖放/popout/单实例/窗口态、40 扩展名安装器、workflow/打包脚本） |
| 真实窗口走查（dev，隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.dev` + 临时 prefs/config/workspace） | PrintWindow 截图核对：`welcome`（Linear 欢迎页/侧栏/46 工具行网格/新补 7 图标）、`settings`（880×600 弹层/主题分节/色板）、`markdown_editor`（标签/大纲/源码高亮/分屏预览/KaTeX/表格/Mermaid 预处理/状态栏）、`--open sample.pdf`（hayro 渲染/工具条缩放翻页/侧栏表单标注/状态栏）、`--open sample.docx`（段落编辑/工具条/状态栏）、`QRAFT_NSH_POPOUT=base64_codec`（独立窗口 Base64 工具面板/配置栏/分栏） |
| 启动参数 | `nsh run` 宿主参数在 `--` 之前被忽略（`--dev-server/--app-id/--name/--icon`），应用参数 `-- --open <path>` 正常路由；修复了启动参数误把宿主 `--icon *.ico` 当文件打开的问题 |
| 单元/集成覆盖 | 新增 TSX 用例 9 条；Rust 保留 219（删除 TSX 侧已接管的 `ensure_extension`、`fit_width_zoom` 两个 Rust 测试）；`nsh test` 警告仅剩 PDF 样本 xref 恢复提示与 debug 期 effect 写入提示 |

### 8.1 交付验证（release 打包，2026-12-18）

| 检查 | 结果 |
| --- | --- |
| `nsh package --target windows --out .nsh/out` | ✓ TSX bundle（150.1 KB js / 183.3 KB bytecode，415ms）；release runner（fat LTO，33m17s，同机其它外部 cargo 构建争用）；产物 `Qraft/Qraft.exe` **71,123,968 B（67.83 MiB）** + `Qraft/nsh/{app.json,bundle.nshc,icon.ico}`；runner 特性含 `editor/highlight/math` |
| `package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh` | 便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **28,846,485 B（27.51 MiB）**，SHA256 `a6bbd476…7abb`；生成 `latest-nsh.json`（version 0.3.8 / windows-x86_64 / 同 sha / size）与 `SHA256SUMS.txt`（Qraft.exe、app.json、zip、manifest） |
| `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（四个资产哈希与 manifest 尺寸一致） |
| `package-nsh-installer.ps1 -PackageDir ... -OutDir dist/nsh -DryRun` | 参数契约通过（`/DAPP_VERSION/APP_DIR/APP_ICON/OUT_FILE`，APP_EXE_NAME=Qraft.exe、`File /r`、`RMDir /r`）；本机无 makensis，NSIS 安装器由 release workflow 生成（未签名） |
| release 真实窗口（`dist/nsh/Qraft/Qraft.exe`，隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.release` + 临时 prefs/config/workspace） | PrintWindow 截图核对：`welcome`（Linear 欢迎页/侧栏/统计/分类工具行）、`QRAFT_NSH_ROUTE=markdown_editor`（KaTeX/表格/代码/大纲/主题）、`--open sample.pdf`（hayro 渲染/工具条/侧栏/状态栏）、`--open sample.docx`（Word 段落编辑）；单实例交接：已运行时再 `--open sample.docx` 由原 Qraft 进程打开并切到 Office 页（仅 1 个 Qraft 进程）；`QRAFT_NSH_POPOUT=base64_codec` 打开独立 Base64 窗口（916×679） |
| `scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3`（默认指向 `dist/nsh/Qraft/Qraft.exe`，隔离 `cn.wait.qraft.perf`） | 启动 649.3 / 457.3 / 472.0 ms → 中位 **472 ms**（门槛 550）；RSS 80.75 / 81.34 / 80.90 MB → 中位 **80.90 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）；**BUDGET_OK**（退出码 0） |
| 静态门禁（交付态） | `check-nsh-parity` **10/10**；`verify-release-tag.mjs v0.3.8 --skip-git` 通过（7 处版本 + 双更新日志）；`check-gpui-parity` **18/18**；`git diff --check` 退出 0 |
| 截图 | 仅保存在本地忽略目录 `apps/desktop-nsh/gui-test-screenshots/`（`n8-release-*.png`），未入库 |

## 9. N9（Tauri 业务能力全对齐与生产级收口，2026-12-19）

| 检查 | 结果 |
| --- | --- |
| 最新版本复核 | crates.io `nsh-cli`/`nsh-core`/`nsh-base` newest=`0.10.1`；GitHub Release `v0.10.1`（2026-12-18）；本机 CLI `nsh 0.10.1 (b799cb0)`；nightly `0.10.0` 因 Rust nshm 版本不兼容不采用 |
| ext `cargo fmt -- --check` | 通过 |
| ext `cargo clippy --all-targets -- -D warnings` | 退出 0（仅既有 MSRV 提示） |
| ext `cargo test --locked` | **260 passed / 0 failed**（含 46 工具样例冒烟 46/46、PDF/Office/Markdown、偏好契约、编码/文本/JSON/正则纯逻辑） |
| `nsh check` | ✓ No type errors in .（ext crate check + tsc） |
| `nsh test`（全量 ×2） | **283 passed / 0 failed**（Rust 260 + TSX 23）；新增用例覆盖专用视图（Base64/哈希/证书/公钥/JSON↔CSV/JSON 表格/进制/重复行/列表比对/文件夹/二维码/图片×4）、编辑器格式面板/标签固定·重命名·重开、Markdown 工具栏/front matter/复制富文本、PDF 连续页/点击落点/脏关闭确认、Office 详情与脏关闭确认 |
| `node scripts/check-nsh-parity.mjs` | **11/11 PASS**（新增「N9 业务能力与工作区对齐」：25 专用视图 + 编码/冲突/标签/格式工具栏/连续 PDF/Office 详情/新桥接路由 + 主题字体 token） |
| 根 workspace | `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 退出 0；`cargo test --workspace --locked` 退出 0 |
| Tauri 薄壳 | `cargo fmt --check` 通过；`cargo clippy --all-targets -- -D warnings` 退出 0；`cargo check --locked` 退出 0 |
| 桌面前端 | `pnpm prettier --check "src/**/*.{ts,tsx,css}"` 通过；`pnpm lint` 0 errors（159 既有 warnings）；`pnpm typecheck` 退出 0；`pnpm test` 全量 2221/2222（`ToolPanel` keepalive 用例在并行 Rust LTO 构建高负载下 20s 超时，隔离重跑 `ToolPanel.test.tsx` 5/5 通过） |
| `verify-release-tag.mjs v0.3.8 --skip-git` | 通过（7 处版本 + 双更新日志） |
| `check-gpui-parity.mjs` | **18/18** |
| `git diff --check` | 退出 0 |

### 9.1 功能落地摘要

- **专用视图 25 个**：`views/codecs.tsx`（Base64/哈希/证书/公钥）、`views/converters.tsx`（时间戳/颜色/Cron/OTP/JWT/IP）、`views/data-tools.tsx`（JSON↔CSV/JSON 表格/进制/重复行/列表比对/文件夹分析）、`views/media.tsx`（二维码/图片转换/PNG 压缩/色盲/图片元数据）、`views/json-formatter.tsx`、`views/regex-lab.tsx`、`views/text-processor.tsx`、`views/text-compare.tsx`；其余 17 工具共享通用面板（配置栏/分栏/extra 表·行/预览/文件通道/Send-to）。
- **编辑器**：编码探测与切换（复用 `qraft-runtime::media::text_encoding`）、EOL/缩进/语言格式 Popover、大文件只读（>2 MB）、外部修改轮询/保存冲突覆盖·重载·取消、标签固定/右键/重命名/移动/重开/中键关闭、换行与字号持久化、Alt+1..9。
- **Markdown**：完整格式工具栏（15 按钮）、front matter 解析标签条、复制富文本（`Clipboard.write({text, html})`）/HTML 源码、标签固定/右键/重命名/移动、hydration 防覆盖竞态。
- **PDF**：按可见范围懒渲染连续滚动、滚轮缩放/Ctrl 缩放、页面点击落点标注、PNG/JPEG（按缩放）导出、合并已开标签、脏关闭确认。
- **Office**：标签类型图标、详情条、脏关闭确认。
- **N9 新桥接路由**：`files.read_text_encoded` / `files.write_text_encoded`（编码探测/编码 + mtime 乐观校验）/`files.stat`；`pdf.export_png` 支持 `format`。
- **release 窗口冒烟**：`dist/nsh/Qraft/Qraft.exe` 可独立启动并创建标题为 `Qraft` 的窗口；包内含 `nsh/{app.json,bundle.nshc,icon.ico}`，bundle 哈希与 `nsh build --release` 输出一致（`5abfed99…d427`）。

### 9.2 release 打包与性能

| 检查 | 结果 |
| --- | --- |
| `nsh package --target windows --out .nsh/out` | ✓ TSX bundle（482.2 KB js / 529.7 KB bytecode，364 ms）；release runner（fat LTO，51m55s，受同机多项目 cargo/rustc 争用）；产物 `Qraft/Qraft.exe` **74,454,016 B（71.00 MiB）** + `Qraft/nsh/{app.json,bundle.nshc,icon.ico}`（bundle 542,408 B）；成功退出 0；本机无 Inno Setup，生成 `.nsh/out/Qraft.iss` 未生成安装器（发布 CI 安装工具链后生成） |
| `nsh build --release` | ✓ Built App.tsx into `.nsh/out`（482.2 KB js / 529.7 KB bytecode，462 ms） |
| `package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh` | 便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **30,191,167 B（28.79 MiB）**，SHA256 `83b9e431…8ee0`；`Qraft/Qraft.exe` SHA256 `89942d19…5d78f`；生成 `latest-nsh.json`（version 0.3.8 / windows-x86_64 / 同 sha / size 30191167）与 `SHA256SUMS.txt`（Qraft.exe、app.json、zip、manifest） |
| `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（四个资产哈希与 manifest 尺寸一致） |
| `scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3`（隔离 `cn.wait.qraft.perf`，route=welcome） | 3 轮启动 667.3 / 453.8 / 406.5 ms → 中位 **453.8 ms**（门槛 550）；RSS 84.13 / 84.05 / 83.62 MB → 中位 **84.05 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）；**BUDGET_OK**（退出码 0）。注：同机其它项目并行 cargo/rustc/gradle/qemu 构建时曾多次出现启动中位 577–1863 ms 的波动（RSS/CPU 始终达标），安静窗口复测达标 |
| release 窗口冒烟 | 隔离环境启动 `dist/nsh/Qraft/Qraft.exe`（`QRAFT_APP_IDENTIFIER=cn.wait.qraft.n9release`，`QRAFT_NSH_ROUTE=base64_codec`）：`MainWindowHandle` 非零、`MainWindowTitle=Qraft`、进程存活，随后测试清理进程 |

## 10. N10（Tauri 功能零缺位与生产级交付，2026-12-20）

> 计划与原子节点见 `05-n10-full-delivery-plan.md`；对齐结论见 `02-alignment-report.md` §9。

| 检查 | 结果 |
| --- | --- |
| 最新版本复核 | crates.io `nsh-cli`/`nsh-core`/`nsh-base`/`nsh-updater` newest=`0.10.1`；GitHub Release `v0.10.1`（2026-12-18）；本机 CLI `nsh 0.10.1 (b799cb0)`；nightly `f82061a`（2026-12-19）仍为 `0.10.0` 且与 ext `nsh-core 0.10.1` 冲突，不采用 |
| ext `cargo fmt -- --check` | 通过 |
| ext `cargo clippy --all-targets -- -D warnings` | 退出 0（仅既有 MSRV / vendored `sqlformat` manifest 提示） |
| ext `cargo test --locked` | **263 passed / 0 failed**（含 46 工具样例冒烟、`formatter_extras_expose_stats_and_xsd_issues`、`folder_operations_roundtrip`、`large_file_helpers_work_on_temp_file`、PDF/Office/Markdown、偏好契约） |
| `nsh check` | ✓ No type errors in .（ext crate check 12.2s + tsc） |
| `nsh test`（全量 ×2，修复后） | **294 passed / 0 failed**（Rust 263 + TSX 31）：38.2s / 35.9s；隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` 与临时 prefs/config/workspace，运行前清理。修复前另跑 2 次（17m12s / 1m27s，首轮重建 headless runner 且受同机构建争用）；新增用例覆盖 17 工具专用视图、文档格式化/XSD/生成器/编解码/媒体、DiffView 比较、Markdown WYSIWYG、编辑器导航/命名/大文件流式/历史对比、色板与虚拟历史 |
| `node scripts/check-nsh-parity.mjs` | **12/12 PASS**（N10 项：46 工具全专用视图/工作区、RichEditor/DiffView、大文件/历史/目录树/拖拽/菜单、nsh/updater、虚拟历史/流式分析/批量另存、5 色板、SBOM/`latest.json` 与 workflow 接线） |
| `verify-release-tag.mjs v0.3.8 --skip-git` | 通过（7 处版本 + 双更新日志） |
| `check-gpui-parity.mjs` / `check-rune-parity.mjs --release` | **18/18** / **23/23** |
| 根 workspace | `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 退出 0；`cargo test --workspace --locked` 退出 0 |
| Tauri 薄壳 | `cargo fmt --check` 通过；`cargo clippy --all-targets -- -D warnings` 退出 0；`cargo check --locked` 退出 0 |
| 桌面前端（参考壳，冻结只读） | `pnpm prettier --check "src/**/*.{ts,tsx,css}"` 通过；`pnpm lint` 0 errors（159 既有 warnings）；`pnpm typecheck` 退出 0；`pnpm test` 2221/2222 —— `SearchDialog.test.tsx > 切换到功能模式再切回文本模式,匹配选项复位` 全量并行负载下 20s 超时（已知 flaky，冻结壳未改动），隔离重跑 `SearchDialog.test.tsx` **27/27 通过** |
| `nsh package --target windows --out .nsh/out` | 首次 release runner 构建 37m58s（fat LTO，同机多会话构建争用）；最终笔（PanelHeader 换行修复）增量构建：TSX bundle 605.1 KB js / 677.7 KB bytecode（454 ms），打包 2.7s；产物 `Qraft/Qraft.exe` **81,089,024 B（77.33 MiB）** + `Qraft/nsh/` + 更新归档 `Qraft-0.3.8-windows-x86_64.zip` **33,853,342 B**；本机无 Inno Setup，生成 `.nsh/out/Qraft.iss` |
| `package-windows.mjs --skip-build --package-dir .nsh/out/Qraft --out-dir dist/nsh` | 便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **32,712,270 B（31.20 MiB）**，SHA256 `586858d8…f6848`；更新归档 SHA256 `3c514fe8…6478c`；`nsh update-manifest` 生成 `latest.json`（id `cn.wait.qraft` / version 0.3.8 / `windows-x86_64` url `https://github.com/mecoren/qraft/releases/download/v0.3.8/…` / 同 sha / size 33853342）；`latest-nsh.json`；CycloneDX 1.5 SBOM **465 组件**；`SHA256SUMS.txt` 覆盖 7 资产；`Qraft.exe` SHA256 `af344527…4098` |
| `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（7 资产哈希、便携 zip/latest-nsh、更新归档/latest.json、SBOM 字段与属性一致） |
| `scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3`（隔离 `cn.wait.qraft.perf`，route=welcome） | 启动 587.4 / 419.5 / 375.7 ms → 中位 **419.5 ms**（门槛 550）；RSS 84.70 / 85.64 / 85.35 MB → 中位 **85.35 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）；**BUDGET_OK**。此前同机满载轮次曾出现 2369.8 ms 中位（RSS/CPU 仍达标），负载回落后复测达标 |
| release 窗口冒烟 | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 prefs/config/workspace，释放包 `dist/nsh/Qraft/Qraft.exe` 启动 `welcome` / `settings` / `xml_formatter`（`QRAFT_NSH_SAMPLE=1`）/ `markdown_editor` / `history`：窗口标题均为 `Qraft`，PrintWindow 截图 38–89 KB 非空；发现并修复 Markdown 预览标题栏动作按钮在 1200 宽三栏下被裁切（`PanelHeader wrap` 换行）后重捕确认全部按钮可见；截图仅存本地忽略目录 `apps/desktop-nsh/gui-test-screenshots/n10-*.png`，未入库 |
| 已登记边界 | 目录树交互仅真机/底层 Rust 覆盖，未进无头用例；在线更新下载/安装/验签未在已发布 Release 上端到端实测（未配置 `updater.publicKey`，清单不验签）；无 Inno Setup 本机未产出安装器；仅 Windows x64 |

## 11. N11（基准功能缺口补齐与生产交付，2026-12-20）

| 检查 | 结果 |
| --- | --- |
| 缺口审计 | 冻结 Tauri 参考壳 vs NSH 只读审计：12 项缺口（P1 5 / P2 7）全部落地；计划与剩余边界落盘 `06-n11-parity-gap-plan.md` |
| ext `cargo fmt -- --check` | 通过 |
| ext `cargo clippy --all-targets -- -D warnings` | 退出 0（仅既有 MSRV/sqlformat 提示） |
| ext `cargo test --locked` | **264 passed / 0 failed**（新增 `files::tests::detects_binary_samples`） |
| `nsh check` | ✓ No type errors in .（ext crate check + tsc） |
| `nsh test`（全量 ×2，隔离目录） | **298 passed / 0 failed**（Rust 264 + TSX 34）：40.3 s / 39.9 s；新增用例覆盖文件夹分析结构化面板/文本视图/文件详情、文本比较文件/补丁/折叠、Send-to 左右栏、JSON 转义/去转义/展开嵌套/时间戳/树展开折叠、正则 24 模板 + 搜索、重复行导出按钮、编辑器二进制护栏/Markdown 分栏预览、全局搜索命中行列跳转、QR 图像输入自动切读取、剪贴板/取色器入口、Markdown 外部修改冲突与重载 |
| `node scripts/check-nsh-parity.mjs` | **13/13 PASS**（新增「N11 基准功能缺口补齐」；数据契约项允许 `src/clipboard-image.ts` 仅读剪贴板本地 URL 且无外网地址；双语 EXTRA 512 + `looks_binary` 文案） |
| `node scripts/verify-release-tag.mjs v0.3.8 --skip-git` | 通过（7 处版本一致，双更新日志齐全） |
| `check-gpui-parity.mjs` / `check-rune-parity.mjs` | **18/18** / **46/46 · 0.3.8** 通过 |
| 根 workspace | `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 退出 0；`cargo test --workspace --locked` 退出 0 |
| Tauri 薄壳（冻结） | `cargo fmt --check` 通过；`cargo clippy --all-targets -- -D warnings` 退出 0；`cargo check --locked` 退出 0 |
| 参考壳前端（冻结只读） | `pnpm prettier --check "src/**/*.{ts,tsx,css}"` 通过；`pnpm lint` 0 errors（159 既有 warnings）；`pnpm typecheck` 退出 0；`pnpm test` **191 files / 2222 tests passed** |
| `nsh package --target windows --out .nsh/out` | ✓ TSX bundle **638.3 KB js / 715.7 KB bytecode**（570 ms）；release runner **48m46s**（同机多会话 cargo 构建争用）；产物 `Qraft/Qraft.exe` **81,452,032 B（77.68 MiB）** + `Qraft/nsh/` + 更新归档 `Qraft-0.3.8-windows-x86_64.zip` **33,997,017 B**；本机无 Inno Setup，生成 `.nsh/out/Qraft.iss` |
| `package-windows.mjs --skip-build --package-dir .nsh/out/Qraft --out-dir dist/nsh` | 便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **32,847,413 B（31.33 MiB）**，SHA256 `5a10c72c…91dc`；更新归档 SHA256 `c798eaa1…d8d64`；`nsh update-manifest` 生成 `latest.json`；`latest-nsh.json`；CycloneDX 1.5 SBOM **465 组件**；`SHA256SUMS.txt` 覆盖 7 资产；`Qraft.exe` SHA256 `fa259626…dde565d4` |
| `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（7 资产哈希、便携 zip/latest-nsh、更新归档/latest.json、SBOM 字段与属性一致） |
| `scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3` | 负载 59%（qemu/gradle）首测中位 853.8 ms（RSS 85.24 MB / CPU 0%，仅启动项未达）；负载 40% 复测 490.5 / 325.8 / 333.9 ms → 中位 **333.9 ms**（门槛 550）；RSS 85.79 / 84.98 / 84.93 MB → 中位 **84.98 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）；**BUDGET_OK** |
| release 真窗冒烟（隔离 `cn.wait.qraft.test` + 临时 prefs/config/workspace） | `QRAFT_NSH_ROUTE=welcome` / `folder_analyzer`（`QRAFT_NSH_SAMPLE=1`，结构化面板显示 3 文件 / 0 目录 / 1.7 KB 与扩展名表）/ `json_formatter`（样例 + 新工具条动作按钮）：窗口标题均 `Qraft`，PrintWindow 截图 81,975 / 45,246 / 47,275 B 非空，布局无破损；截图仅存本地忽略目录 `apps/desktop-nsh/gui-test-screenshots/n11-*.png`，未入库 |
| 已登记边界 | 见 `06-n11-parity-gap-plan.md` §2 与 `02-alignment-report.md` §10：全局搜索逐文件替换/分页/行内高亮、JSON 多文档标签/精度告警、文本比较多文档/同步滚动/块复制、Markdown 粘贴图片资源/打印、全局 Ctrl+V 捕获、原生 `<input type="color">` 不在 N11 范围；仅 Windows x64、安装器未签名、在线更新未在真实 Release 端到端实测 |
