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
