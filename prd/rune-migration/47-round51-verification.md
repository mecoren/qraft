# Rune 第 51 轮最新 dev 快照升级与端到端交付验收（2026-12-20）

> `desktop-rune` 0.3.8 · 基线 `main @ ce6a30d3`（`main == origin/main`）
> 节点提交：`02ea4e24`（N1）→ merge `38a46448`；`0ff5e218`（N2）→ merge `de46f47e`；
> `b4693de0`（N3）→ merge `ad46f659`；文档与交付回填见文末
> 快照：`anomalyco/rune` `dev @ c5cfdca44d4fd69710fa1b67bc4db72a05734d17`（2026-12-20 14:42:16 +1100，
> 相对第 50 轮记录的 `2d290c88` 再前进 23 提交；本轮开始时工作区快照实际落在旧提交 `e3e36f92e`，一并升至最新；
> 相对 `e3e36f92e` 为 +358 提交）
> 快照 `Cargo.lock` SHA-256：`f22fd419ae0cf82734c787b08db1ad4b57bd1bdef18aa52d02711b894753c574`；
> 应用 `Cargo.lock` 5228 行（sha256 `e6e548a27d2d2d675cdf31f04776bed9befdaf201552a677b86d5f3ff0c1a341`，本轮无变化）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | rune / rune-kit 固定到 GitHub `anomalyco/rune` `refs/heads/dev` 最新 `c5cfdca44d`（相对 `2d290c88` +23 提交：paint / layout / text / render 性能批次、focus 修复、motion 修复等）；上游仅 `crates/rune-kit/Cargo.toml` 增加 `spatial_scrollbar` 测试声明，workspace `Cargo.lock` 无变化 |
| 构建与测试 | `bash scripts/check.sh` 连续两轮退出 0：**545 passed / 0 failed / 2 ignored**（12.37s / 10.61s；较第 50 轮 533 增加 12 条回归用例）；`fetch-rune-snapshot.sh --check` commit + lock sha 一致；`cargo check --locked --all-targets` 退出 0 |
| 静态门禁 | `node scripts/check-rune-parity.mjs --release --write` **23/23** 通过（tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0），`parity-report.md` 已刷新；`scripts/check-rune-installer.mjs` OK（扩展名 40 / ProgId `Qraft.Rune`）；`node scripts/release.mjs --check` 通过 |
| 参考与基准审计 | 参考 opencode / opencode-rune / rune / CodeNomad / darkline 的 rune 用法与 UI/性能实践；以 Tauri 参考壳逐工具/壳层审计，核对并收口 9 项用户可见差异（见 §4），其余外围差异如实写入 README 边界 |
| UI / 交互与健壮性 | 31 处主滚动视口加 `scroll_edge_fade`；页面级 `panic_boundary` + 整窗 `recover_panics_with` + `panic.log` 落盘与重试；关于页组件清单改为 Rune 壳专用（4 核心 + 52 依赖）；新增 `clipboard` 场景（53 场景） |
| 截图矩阵 | 53/53 场景 ×1200×800 非空（135,704–590,222 B）；24/24 窄宽（900×640 / 800×600 × 12 场景）非空（126,553–352,626 B）；异步场景 `markdown-math` / PDF 四场景 / `office` 以 `--at 2 --settle --realtime` 补采并核对真实渲染 |
| 生产交付 | release 构建 `--locked --no-default-features` 退出 0（28m26s）→ exe **76,345,856 B（72.81 MiB）** sha256 `bf849287…c436`；干净 checkout @ `27940539` 打包 → 便携 zip **30,644,203 B（29.22 MiB）** sha256 `c25fa51e…cf2b` + SBOM **526 组件**，`verify-portable --require-clean` 连续两次 **5/5 OK**；真窗性能复测 3 轮中位 **33.1ms / 65.06MB / 0%**，三项预算全部满足（第 49 轮 idle 遗留关闭） |

## 2. 最新 dev 快照升级（`02ea4e24` → merge `38a46448`）

- 拉取 `main` 核对 `main == origin/main`，本地无未合并分支；建分支 `feat/rune-round51-delivery`；落盘
  `46-round51-latest-dev-delivery-plan.md` 与 §GOAL Loop 账本。
- `.refs/rune` 从旧提交 `e3e36f92e` 切到上游 `dev` 最新 `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`
  （2026-12-20 14:42 +1100）。相对第 50 轮记录的 `2d290c88` 的 23 提交覆盖：
  - paint：`BankStamp` 复用与 `k.moved` 跳过（`#10389`）、128-bit `AnimationStore` 属性掩码（`#10406`）、
    `has_above/has_raise` 按滚动视口作用域（`#10391`）、hover/虚拟吸顶/稳定阴影纯滚动吸收（`#10392`）、
    `LiveRect` 与滚动条等待轨吸收（`#10395`）、`paint_contained` 与非 2 次幂整像素位移（`#10412`）、
    跨 resize 保留 `SpatialNode` X 裁剪与 `PaintKeep`（`#10418`）、未变 `BankStamp` 片段拷贝（`#10425`）；
  - layout：clamp-aware `max_w` 缓存键与 `LiveSizeScratch` 复用（`#10410`）、跳过已清零隐藏子树（`#10423`）；
  - text：去掉逐字形 Coverage/ClassDef 二分（`#10413`）、ASCII 单字形探测缓存与 1 字形 GPOS 跳过（`#10390`）、
    CFF1 校验字节跨度缓存（`#10414`）、纯 LTR Markdown 跳过 BiDi 隔离符（`#10421`）；
  - render/host/image：空闲阴影裁剪后紧凑字形未淡出态兜底（`#10417`）、macOS 系统强调色惰性解析（`#10424`）、
    SVG 默认字体惰性种子（`#10422`）、macOS Metal 预编译固定管线（`#10429`）；
  - fix：motion 保持进入 tween（`#10405`）、模态容器 `web_focus` 焦点保留（`#10407`）、Linux 高分辨率滚轮（`#10409`）。
- 上游 manifest：仅 `crates/rune-kit/Cargo.toml` 新增 `[[test]] name = "spatial_scrollbar"`；`Cargo.lock`
  无变化（指纹 `f22fd419…`），应用 `Cargo.lock` 保持 5228 行。
- 同步：`Cargo.toml` 快照注释、`scripts/fetch-rune-snapshot.sh` commit、README 快照描述；`cargo check --locked
  --all-targets` 退出 0（3m01s）；`check.sh` 533 passed / 2 ignored（14.39s）；parity `--release` 23/23。

## 3. 参考项目审计（opencode · opencode-rune · rune · CodeNomad · darkline）

| 参考 | 观察 | 本壳采用 / 结论 |
| --- | --- | --- |
| `refproj/rune` | 新快照 API：`scroll_edge_fade` / `ScrollFade`、`virtual_row_heights` / 吸顶、`panic_boundary` / `recover_panics_with`、`ToastStack`、`Dialog` 新能力、`SortableList`、FindBar、`CodeView` 等 | 采用 `scroll_edge_fade`（主滚动视口边缘渐隐）与 `panic_boundary` / `recover_panics_with`（页面级 + 整窗容错）；`ToastStack` 替换（现有自定义 Toast 已支持悬停暂停/动效，视觉差异大，不改）、`CodeEditor` 绘制钩子仍受上游边界限制 |
| `opencode-rune` | `opencode-ui` 浮层/Toast/命令面板分层；`RetainedRegion` 包裹高频叶岛；禁止持久 `backdrop_blur`；懒填充 overscan；`dispatch` 后台释放大对象 | 不新增依赖/抽象层；确认本壳虚拟列表已用固定行高与 overscan、`CpuFirst::Only` 不触 GPU 模糊；本轮将滚动边缘渐隐与 panic 兜底落地，避免引入整套 UI 框架重写 |
| `CodeNomad` | `rune-style-policy` 语义 token 治理；`rune-theme-codenomad` 用 `Cx::provide` + `Kit` 子树作用域；`Select`/`Tabs` 等控件统一 16px 与 roving focus | 本壳已有 `Theme`/`Kit` 每帧缓存与统一 `ui` 常量；不引入 syn 级策略脚本；确认现有 Linear 主题与圆角/间距 token 已收口 |
| `darkline` | `DESIGN.md` 体验清单：滚动边缘渐隐、Toast 进度线、只动 transform/opacity、reduced motion、按 press 即执行；`AppSpec` 的 `on_rest`/`on_visibility`/`settle_ready` | 采用滚动边缘渐隐（`scroll_edge_fade`）；现有 250ms 页面位移/浮层缩放/Toast 动效已遵循 transform/opacity 与 reduced motion；`on_rest`/`on_visibility` 暂无清除缓存需求，不新增复杂度 |
| `opencode` | 懒填充时间线 overscan、窗口化长 Markdown、固定 rune rev 逐特性注释 | 本壳此前已对齐（窗口化长 Markdown、显式特性裁剪）；本轮无新依赖 |

## 4. Tauri 基准核对与落差收口

### 4.1 N2（`0ff5e218` → merge `de46f47e`）

**滚动与健壮性**

- **滚动边缘渐隐**：31 处主滚动视口加 `scroll_edge_fade`（welcome、侧栏、工具配置/批量列表/JSON 树/比较/文件夹/重复检测/编辑器列表、PDF 页列表/表单/标注/连续页、Office 表格/幻灯片/Word、Markdown 大纲/预览、历史、扩展、设置、关于、命令面板、搜索、大文件命中与正文、编辑器历史、更新模态），宽度按内容层级 12/16/20/24。
- **渲染 panic 兜底**：`view` 内容区包 `rune::panic_boundary("page-content", …)`，单个页面/工具渲染 panic 只替换内容区并保留标题栏/侧栏；主窗口与 popout 同时配 `recover_panics_with`（整窗兜底）、`capture_panic_location(true)`、`on_panic` 写数据目录 `panic.log`；兜底卡片提供「重试」（页面级 `recover_panic_at` / 整窗 `recover_panic`）。新增 `page_panic_boundary_falls_back_and_recovers`、`window_panic_recovery_renders_fallback`。

**Tauri 行为对齐**

- 颜色转换默认输入格式 `hex` → `auto`（对齐 Tauri `ColorConverter` `from_format: 'auto'`）。
- 二维码默认模式 `generate` → `scan`（对齐 Tauri `QrcodeTool`）；`set_file("qrcode_tool", …)` 自动切 `scan` 并立即执行识别；剪贴板图片粘贴在生成/读取两页都接受（粘贴后切读取）。
- 剪贴板建议条由单条提示改为最多 3 个可点击 chip + 标签 + 关闭（对齐 Tauri `ClipboardDetectBar` / GPUI `clipboard_bar`）。
- JSON 树形视图标题栏补「发送到」「复制」动作（复用输出卡动作行）。
- send-to 文本编辑器改为新建/复用「来自其他工具」标签承载，不覆盖当前标签正文（对齐 Tauri `openDroppedText`）。
- 二次启动经 `on_open_args` 转发文件后仍调用 `handle.focus()` 聚焦已有窗口（修复 README 既有声明）。
- 全局搜索默认模式改为文本（对齐 Tauri Ctrl+Shift+F「在文件中查找」语义）；`search` 场景显式切功能模式保留截图覆盖。

**关于页与文档**

- 关于 → 开源组件改为 Rune 壳专用清单 `ui/about_deps.rs`（4 核心组件：rune / rune-kit / qraft-core / qraft-runtime + 52 个直接 Rust 依赖，含版本/许可/描述/仓库链接），不再显示 Tauri/React 前端组件；新增 `about_components_list_rune_deps_without_tauri_frontend`。
- README 同步 Base64 音视频/PDF 无内嵌预览、二维码默认读取、颜色自动识别、搜索默认文本、关于组件、panic 兜底；新增 `clipboard` 场景（53 场景）。
- 新增回归：`color_converter_and_qrcode_defaults_match_tauri`、`clipboard_bar_renders_up_to_three_detection_chips`、`send_to_text_editor_opens_new_tab_and_reuses_it`、`qr_file_input_switches_to_scan_mode`（并更新 `launch_args_forward_relative_file_and_clipboard_tool_gate` 断言）；测试 533 → 540。

### 4.2 N3（`b4693de0` → merge `ad46f659`）

- **JWT 有效期**：`jwt()` 在后端输出前追加「状态: 有效 / 已过期 / 尚未生效」与 `iat` / `nbf` / `exp` 本地时间（中英双语，状态写入 `Outcome.status`），对齐 Tauri `JwtParser` 徽章与 claims 可读化；新增 `jwt_reports_validity_and_readable_claims`。
- **正则模板库**：复用 GPUI/Tauri 共享 `REGEX_TEMPLATES`（5 分类 24 模板）与 GPUI 生成双语表 `i18n::lookup`（`zh_cn.rs` / `en_us.rs` 静态表，二分查找）；正则输入栏新增「模板」菜单（分类分隔 + 模板名称 + pattern 描述），选中写入 pattern/sample 与对应开关（i/m/s/x/U/R）并执行；新增 `i18n_lookup_reads_shared_regex_template_labels`。
- **文本处理行/词操作**：配置区新增「行/词」行：词频（`值\t次数`）、删含关键字行（大小写不敏感）、加前缀、行编号；导出既有 `text_ops` 纯函数（`word_frequency` / `remove_lines_containing` / `add_prefix` / `number_lines`）并补单测；输出卡新增「发送到」；新增 `text_processor_renders_line_ops_and_word_frequency_actions`。
- **多文件拖放**：根拖放与工具输入卡拖放改为逐个 `set_file`（文本编辑器开多个标签、文档工具按路径开标签/刷新；批量工具仍走批量队列）。
- **侧栏右键**：工具行右键菜单首项新增「在新窗口打开」（`open_popout`，对齐 Tauri/GPUI）。
- **文档**：README 同步文本处理/正则模板/JWT/多文件拖放/侧栏 popout 与剩余外围差异边界；welcome 实测更新为 503 布局节点 / 558 字形；测试 540 → 545。

## 5. 回归与验证

- 全量测试 545 passed / 0 failed / 2 ignored（网络更新检查 2 条 `#[ignore]` 保持）。
- 定向截图核对：`clipboard`（3 chip 建议条）、`about-components`（核心组件 / Rust 依赖）、`json-tree`（标题栏动作）、`qr-scan`（默认读取模式 + dropzone）、`welcome` / `palette`（滚动边缘渐隐）、`textproc`（行/词行 + 发送到）、`regex-table`（模板入口）、`toast` / `search` / `markdown-math` / `pdf-continuous` 等。

## 6. 门禁与产物

### 6.1 全量门禁

```text
rune-r51-final-1.log: test result: ok. 545 passed; 0 failed; 2 ignored; finished in 12.37s (EXIT=0)
rune-r51-final-2.log: test result: ok. 545 passed; 0 failed; 2 ignored; finished in 10.61s (EXIT=0)
rune parity: tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · release 23/23 — 通过
check-rune-installer: OK（扩展名 40，ProgID Qraft.Rune，exe qraft-rune.exe）
release --check: 静态接线通过（未编译）
```

### 6.2 无头截图矩阵

- 最终矩阵（每场景独立数据目录，避免 prefs 串场景）：
  - 53 场景 ×1200×800：**53/53 非空**，135,704–590,222 B，`FULL_FAIL=0`；
  - 窄宽 24 张（900×640 / 800×600 × 12 场景）：**24/24 非空**，126,553–352,626 B，`NARROW_FAIL=0`；
  - 异步场景（`markdown-math` / `pdf` / `pdf-continuous` / `pdf-form` / `pdf-mark` / `office`）加 `--at 2 --settle --realtime`，样例文件取 `apps/desktop-nsh/assets/fixtures/sample.{pdf,docx}`；抽查 KaTeX 公式、PDF「1 页已渲染（可视窗口）」位图、Office docx 文本均真实渲染。

### 6.3 release 构建与打包

- release 构建：`cargo build --release --locked --no-default-features` 退出 0，耗时 **28m 26s**（fat LTO）；
  `qraft-rune.exe` **76,345,856 B（72.81 MiB）**，sha256 `bf84928788612796f318918d77625448f2a3f5d37d20be97dc07dc982f64c436`。
- 便携包（干净 worktree @ `27940539` 运行 `node scripts/package.mjs`）：
  `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **30,644,203 B（29.22 MiB）**，
  sha256 `c25fa51ea634a4faaa0cc1827a986876319f0baa8232c5dca786846c1576cf2b`；
  `verify-portable.mjs --require-clean` 连续两次 **5/5 OK**（SHA-256、4/4 条目无目录壳、exe FileVersion 0.3.8、
  VERSION.txt 版本/git/rune 快照/rustc、SBOM 526 组件/serial 一致）。
- SBOM：`dist/qraft-rune-sbom.cdx.json`，CycloneDX 1.5，**526 组件**（与 lock 包数一致）。
- 打包后本文件与账本有文档回填提交（与往轮一致：包内 VERSION.txt / SBOM 记录打包提交 `27940539`）。
- NSIS 安装器：本轮未重新打包（脚本与 40 扩展名 / ProgID 对账校验通过，便携包为完整复验对象）。

### 6.4 真窗性能

- 命令：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -RuneExe apps/desktop-rune/target/release/qraft-rune.exe -JsonOut dist/rune-r51/rune-perf-r51-b.json`
- 初测（release 构建后首次启动，系统负载 49%→63%）：

| 轮次 | external (ms) | firstFrame (ms) | rssTree (MB) | idleCpu (%) | procs |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 2890 | 36 | 70.92 | 23.59 | 1 |
| 2 | 62 | 36.9 | 65.21 | 14.67 | 1 |
| 3 | 62 | 33.3 | 64.67 | 0 | 1 |
| 中位 | 62 | 36 | 65.21 | 14.67 | 1 |

  初测 idle CPU 偏高（首轮冷启动 / 系统高负载，其余两轮 14.67% → 0% 波动），按既有流程复测。

- 复测（系统负载 82%→28%）：

| 轮次 | external (ms) | firstFrame (ms) | rssTree (MB) | idleCpu (%) | procs |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 161 | 33.1 | 65.06 | 0 | 1 |
| 2 | 60 | 28.7 | 65.47 | 0.16 | 1 |
| 3 | 76 | 34.7 | 64.91 | 0 | 1 |
| 中位 | **76** | **33.1** | **65.06** | **0** | **1** |

- 预算门禁（以复测中位为准）：firstFrame ≤ 550ms（中位 **33.1ms**，满足）、RSS ≤ 100MB（中位 **65.06MB**，满足）、
  idle CPU ≤ 1%（中位 **0%**，满足；单轮最高 0.16%）；较第 49 轮 idle 6.86% 的遗留已关闭。

## 7. 复现命令

```bash
cd apps/desktop-rune
bash scripts/fetch-rune-snapshot.sh --check              # commit c5cfdca44d + lock sha f22fd419…
bash scripts/check.sh                                   # fmt + clippy -D warnings + test（545 passed / 2 ignored）×2
cargo check --locked --all-targets
cargo build --release --locked --no-default-features    # 发布构建，不编入 tooling
node scripts/package.mjs                                # 便携 zip + sha256 + SBOM
node scripts/verify-portable.mjs --require-clean
cd ../.. && node scripts/check-rune-parity.mjs --release --write
# 无头矩阵：每场景独立 QRAFT_RUNE_DATA_DIR，target/debug/qraft-rune.exe --snap <out>.png --scene <scene>
#   （53 场景 1200×800；窄宽 QRAFT_RUNE_SNAP_SIZE=900x640 / 800x600 × 12 场景；
#    异步场景加 --at 2 --settle --realtime，pdf/office 设 QRAFT_RUNE_PDF_SAMPLE / QRAFT_RUNE_OFFICE_SAMPLE）
```

## 8. 边界与遗留（如实登记）

- 未改 Tauri 参考壳（冻结）；未越界改 GPUI / NSH / mobile-cmp。
- 剩余 Tauri 参考壳外围差异已在 README「已知边界」逐条登记：Base64 音视频/PDF 无内嵌预览；显式执行模型
  （不随输入自动防抖重算）；JSON 数组表格为 Markdown 文本（无交互列排序/CSV 下载）、JSON 历史无固定/删除/清空、
  JSON 文档标签无重命名/固定/关闭确认；证书/公钥只收 PEM 与原始 DER、公钥仅 SPKI；正则无步进调试器；文本比较
  无隐藏未变更/行内差异/折叠/相似度；全局搜索功能模式无工具区块锚点与设置字段级定位；设置仅 Linear 明暗外观。
- 既有外部阻断项不变：编辑器 Minimap/吸顶/参考线/补全（`CodeEditor` 绘制钩子）、LSP、Office 版式还原、
  Markdown WYSIWYG、PDF CMap/CJK、仅 Windows x64 发布、签名/公证、NVDA/IME 真机等均未伪装完成。
- 本轮未重新打包 NSIS 安装器、未运行跨平台实机验证。
