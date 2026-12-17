# Rune 第四十轮验收：升级上游最新 dev 快照与全量回归

> 2026-12-17 · `desktop-rune` 0.3.8 · 基线 `main` @ `70bc3b8`
> 快照：`anomalyco/rune` `dev` @ `03ac00b07da8efb1784bdbcd0d5440ad77a0eafa`（旧 `82bf8554`，跨度 1814 提交）
> 快照 `Cargo.lock` SHA-256：`3175c964ae2c3a23e374f2bcdc92fe53b13b1e3bf6b45fdcea01a178fd795480`

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | **最新 dev 快照**：`fetch-rune-snapshot.sh` 固定到 `03ac00b07`；`Cargo.toml` 指向 `.refs/rune` |
| 迁移编译 | 新快照零编译错误；移除已不存在的 vendored 补丁（第一方 `rune-window` / `rune-layout` / `rune-svg` / GPU 后端），`Cargo.lock` 7665 → 4958 行 |
| 布局回归修复 | 新 `rune-layout` 下 `equal_columns` 子项 `w_full()` 会按容器全宽测量：欢迎页工具网格与设置主题网格曾塌成单列；移除网格项根 `w_full()` 恢复 4 列 / 3 列，并新增 2 个 headless 布局测试防回归 |
| 无头 PDF 场景修复 | 第 39 轮异步加载会在场景写入 `pdf_side_tab` 后恢复标签快照覆盖状态；场景改为同步 `open_pdf_bytes`，`pdf-form` / `pdf-mark` / `pdf-continuous` 正确显示表单/标注/连续页 |
| 测试与门禁 | `check.sh` ×2：**480 passed / 0 failed / 2 ignored**；`fmt` / `clippy -D warnings` 0；46 工具冒烟 ×2 通过；parity `23/23`、GPUI parity `18/18`、three-shell 报告通过、`release --check` 通过、installer 契约 OK |
| 视觉与交互 | 32 个无头场景 + PDF/Office 5 个样例场景退出 0；关键 25 场景目检无回归；debug/release 真窗标题 `Qraft`、响应正常、关闭退出 0；单实例第二实例退出 0 |
| 发布产物 | exe **72,517,632 B（69.16 MiB）**；便携 zip **28,925,765 B（27.59 MiB ≤28）**；NSIS Setup **21,462,062 B（20.47 MiB，≤24MB 门禁；旧 20MiB 软目标 +0.47MiB）**；SBOM 511 组件；`verify-portable` 4/4；静默安装→启动→卸载全清 |
| 性能（受污染） | 同机 `LoadPercentage = 100%`：external 中位 374ms / firstFrame 中位 907.4ms / RSS 93.3MB / 空闲 CPU 0% / 进程数 1；**不写入 baseline 定稿**，需空载复跑 |

## 2. 迁移与配置

- `scripts/fetch-rune-snapshot.sh`：`RUNE_SNAPSHOT_COMMIT` 更新为 `03ac00b07da8efb1784bdbcd0d5440ad77a0eafa`（上游 `dev` HEAD，2026-12-17 01:32 +1100）。
- `Cargo.toml`：
  - 删除 `wgpu-hal` / `naga` / `winit` / `sctk-adwaita` / `parley_engine` 五个 vendor 补丁（新快照已收归第一方 crate，根 `Cargo.toml` 不再有 `[patch.crates-io]`），仅保留 `sqlformat` 本地补丁。
  - rune 特性按实际能力镜像新默认并裁剪：保留 `a11y-tree` / `accessibility` / `desktop-shell` / `native-file-dialog` / `text-edit` / `json` / `cpu-boot` / 图片格式与 `svg` / `svg-raster` / 平台特性；不启用 `embedded-fonts`（启动注入系统字体栈）、`media` / `web-video` / `windows-media` / `macos-media`（Qraft 自有图片与视频路径不依赖 rune 媒体播放）、`pdf-preview`（PDF 由 hayro + 共享 `pdf_*.rs` 渲染）、`spellcheck` / `hunspell`（编辑器未接 rune-spell）、`web-browser`（native 壳）。
  - rune-kit：`default-features = false`，仅启用 `syntax` / `code-editor` / `markdown` / `mermaid` / `math`，不再编入未使用的 chart / node-graph / timeline / media-viewer 等 studio 控件。
  - release profile：`lto = "thin"` → `lto = "fat"`。裁剪后 thin LTO 产物 exe 76,173,824 B / zip 29,767,881 B 仍超 28 MiB 便携预算；fat LTO 将 exe 压到 72,517,632 B、zip 压到 28,925,765 B，且不降低运行时优化级别。
- `README.md` 同步快照来源、零 vendor、特性裁剪与新的 headless 节点/字形读数（565 节点 / 528 字形）。

## 3. 回归修复

### 3.1 `equal_columns` 网格塌成单列

新快照 `dc3e59648` 用第一方 `rune-layout` 替换 `rune-taffy`，随后 `2f4529ff`/`#8394` 对齐 Taffy 0.15 grid fr 算法。实测 `equal_columns` 子项带 `w_full()` 时轨道按容器全宽测量，导致：

- 欢迎页工具网格：每张 `tool-card-*` 宽 936（容器全宽）且排成 1 列；KPI 卡（无 `w_full`）仍为 4 列；
- 设置弹窗主题网格：7 张主题卡各占一整行而非 3 列。

修复：移除 `ui/welcome.rs::tool_card` 与 `ui/settings.rs` 主题卡的根 `w_full()`（网格项默认拉伸填满单元格）。新增回归测试：

- `welcome_tool_grid_lays_out_four_columns`：首行 4 张 `tool-card-*`、卡宽 <260；
- `settings_theme_grid_lays_out_three_columns`：首行 3 张 `palette-*`、卡宽落在三列单元格内。

### 3.2 无头 PDF 场景状态被异步加载覆盖

第 39 轮多文档标签让 `install_pdf_tab` 在加载完成后调用 `restore_pdf_tab`，把 `pdf_side_tab` 恢复为标签快照值（默认 0）；场景闭包在异步加载完成前写入的 `pdf-form`（1）/`pdf-mark`（2）被覆盖。新增 `app::load_pdf_scene` 使用同步 `documents::open_pdf_bytes` 加载样例后再设置场景字段；`pdf`/`pdf-continuous`/`pdf-form`/`pdf-mark` 四场景统一改用该入口。

## 4. 验证证据

```text
cd apps/desktop-rune
bash scripts/check.sh                              ×2  480 passed / 0 failed / 2 ignored；fmt/clippy 0
cargo test --locked -- every_tool_opens_and_renders ×2  1 passed / 0 failed（46 工具循环打开渲染）
cargo build --release --locked --no-default-features     72,517,632 B（fat LTO 30m35s）
node scripts/package.mjs                           zip 28,925,765 B（sha256 7853e8bd…）
node scripts/verify-portable.mjs                   verified: ok（4/4）
powershell scripts/package-installer.ps1 -Arch Amd64  Setup 21,462,062 B（sha256 FCBAAB0E…）
node scripts/check-rune-installer.mjs             OK（40 扩展名 / ProgID Qraft.Rune）
```

- 快照：`bash scripts/fetch-rune-snapshot.sh --check` 输出 commit `03ac00b07…`、lock sha256 `3175c964…`。
- 静态门禁：`node scripts/check-rune-parity.mjs --release` 23/23；`node scripts/check-rune-parity.mjs --release --write` 刷新 `parity-report.md`；`node scripts/check-gpui-parity.mjs` 18/18；`node scripts/three-shell-parity-report.mjs --check` 通过；`node scripts/release.mjs --check` 通过。
- 无头视觉：`--snap` 覆盖 README 32 场景（全部退出 0），另用临时 PDF/XLSX 样例跑 `pdf`/`pdf-continuous`/`pdf-form`/`pdf-mark`/`office`；目检 welcome 4 列卡片、设置主题 3 列、Base64/JSON/编辑器/搜索/命令面板/关于/更新/设置工具/Markdown Mermaid+KaTeX+白名单 HTML/文本比较/正则结果表/JSON 树/文件树菜单/大文件/图片批量/历史/扩展/英文/深色/PDF 表单/标注/连续页/Office 网格均正常。截图仅留本机临时目录，不入库。
- 真窗冒烟：debug 与 release（69.16 MiB）启动后 `MainWindowTitle=Qraft`、`Responding=True`、`CloseMainWindow` 退出 0；release 与安装版均验证；单实例第二进程退出 0。
- 安装/卸载冒烟：静默安装建目录/exe、`HKCU\Software\Classes\Qraft.Rune`、卸载项；安装版启动 `Qraft` 响应并优雅退出 0；静默卸载后目录/ProgID/卸载项全部清除。
- 性能读数：`powershell scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/three-shell-perf-rune-r40.json`；三轮 `external=390/182/374ms`、`firstFrame=392.2/1256.6/907.4ms`、`rssTree=92.89/96.59/93.3MB`、`idleCpu=0/0/0%`，系统负载前/后均 `100%`（外部进程占用），仅记录趋势不更新 baseline；空载时重跑即可定稿。
- 验证时点说明：工作区同时存在另一会话的未提交改动（`src/tools/documents.rs`、`src/tools/mod.rs`、`src/ui/documents.rs`、`src/ui/search.rs` 的 Office 多文档标签/PDF 标签循环/搜索按钮），本清单未改动或回滚这些文件；测试计数包含当时工作区状态，本轮自身新增 2 个网格布局测试。release 产物构建于 2026-12-17 03:40，早于该会话后续的 `office-tab-*` UI 改动（二进制不含该标记）。

## 5. 边界

- 既有边界不变：Office 版式、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/缩进参考线、macOS/Linux 发布、Authenticode、NVDA/IME 真机；PDF 标签键盘切换/中键关闭仍待后续。
- NSIS 安装器 20.47 MiB 超过旧 20 MiB 软目标 0.47 MiB（release 硬门禁为 24 MB，通过）；因新快照首方渲染/布局栈增长，未再通过裁剪功能换体积。
- 新快照依赖 crate 自带 rustc/clippy warning（rune-gpu/rune/rune-font），不影响 `desktop-rune` 自身 `clippy -D warnings` 与发布。
