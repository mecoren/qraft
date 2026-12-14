# Rune 第三十二轮验收记录：编辑器折叠、三壳对标与托管编译

> 2026-12-14 · 基线 `main` @ `25904bb`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局与工具目录以 Qraft Tauri 为真相源；
> 组件工艺、动效与运行时性能以 Argus（GPUI Kit）为质量基准。Argus 的任务管理器
> 业务页面不复刻。

## 1. 第三十一轮第三批入库

本轮先把上一轮未提交的第三批按壳分笔入库并复验：

| 提交 | 内容 |
| --- | --- |
| `26a718a` | Rune：Cron 自然语言、IP 归属（离线 CIDR + 可选 ip-api.com）、PDF 提取/合并、正则工作台五模式与快速参考、跨壳偏好只读导入、Office Word 段落写回 |
| `2002396` | GPUI：Markdown 内联 HTML 白名单、PDF 页面位图（hayro） |
| `918ce35` | i18n：Office 文本编辑 / DOCX 保存文案 |
| `07a7d4c` | 验收、GPUI 台账行级收口（637/409/221）与三壳外部验证登记 |

复验：Rune 403 passed / 2 ignored；GPUI 586 passed；前端 typecheck 0。

## 2. 文本编辑器：括号配对与缩进折叠

- 主编辑区从自绘 `text_input` + 手工行号槽迁移到 `rune_kit::CodeEditor`：
  原生行号槽、括号配对高亮（`highlight_matching_brackets`，跳过字符串/注释）、
  缩进折叠槽、自动缩进与括号自动闭合；保留多光标、查找底色、当前行填充、
  自动换行关闭、水平滚动与状态栏。
- 新增 `tools::editor::fold_ranges`：O(n) 缩进栈扫描，输出 0-based 头行/末行；
  空行计入块但不参与缩进比较，闭合行不隐藏；上限 20k 行 / 1.5 MB。
- 折叠状态按标签独立保存（`EditorTab.folded`），切换标签不串线；`Ctrl+Shift+[` /
  `Ctrl+Shift+]` 折叠 / 展开当前块；标题栏「视图」菜单新增「折叠全部 / 展开全部」。
- 新增 `editor-fold` 无头场景；截图 `r32-editor.png` 与 `r32-editor-fold.png`
  （本机临时目录，未入库）确认行号槽箭头、语法高亮与 2–3 行隐藏。
- 用例：折叠范围（嵌套/制表符/空行/叶子行）、头行查找、行号换算、
  折叠状态切换全部通过；全量 **408 passed / 0 failed / 2 ignored**。

## 3. 三壳统一能力矩阵与每周对标

- 新增 `scripts/three-shell-parity-report.mjs`：聚合 `check-gpui-parity`、
  `check-gpui-ledger --strict`、`check-rune-parity --release`、
  `verify-release-tag --skip-git`，生成 46 工具 × Tauri/GPUI/Rune 存在性矩阵、
  版本、快捷键、发版资产与已知边界。
- 报告输出默认 `three-shell-parity-report.md`（已加入 `.gitignore`），
  CI `rune-static` 每次 push/PR 运行；`.github/workflows/three-shell-parity.yml`
  每周一 01:00 UTC 生成并上传 artifact 30 天。
- 负向验证：在临时 worktree 删除 Rune `base64_codec` 分发臂后，报告退出码 1、
  Rune 显示 45/46；恢复后 46/46，退出码 0。
- `prd/rune-migration/04-release-process.md` §8 增补该机制入口。

## 4. 托管 runner 编译诊断

- 新增 `apps/desktop-rune/scripts/fetch-rune-snapshot.sh`：从 `Cargo.toml` 解析
  path 依赖，按固定 commit `82bf8554d3e0f76b8d518ab29421be7866ec6e43` 浅克隆到
  仓库兄弟目录，输出 commit 与 `Cargo.lock` SHA-256；本地 `--check` 通过，
  指纹 `68077cb112b8f5ba747f7c31713e3cb35745e0de51405ff155ee19130772fa05`。
- 临时目录真实浅克隆验证通过（commit 与 lock 指纹与预置快照一致）。
- 新增 `.github/workflows/rune-hosted-compile.yml`：托管 Windows 跑 `check.sh`，
  Linux / macOS 跑 `cargo check`，均 `continue-on-error` 作为诊断；自托管
  `rune-compile.yml` 仍是正式发版门禁，`rune-static` 继续静态对齐。

## 5. 启动性能

## 5. 启动性能

release 二进制 79,185,408 B（75.5 MiB），`FileVersion 0.3.8`。测量时同机仍有其它
Rust 构建收尾，外部 6–9 秒的读数已丢弃；下表为负载回落后重测。

| 指标 | 结果 |
| --- | --- |
| 应用内 view 阶段（3 轮） | theme 0.12–0.20 ms / titlebar 0.06–0.10 ms / sidebar 0.58–3.04 ms / page 0.87–13.81 ms；合计 **≤17 ms** |
| 首帧 CPU（`--snap`，3 轮） | **80.87 / 64.98 / 68.76 ms**，1451 instances |
| headless GPU 初始化 | **643.0 / 1450.7 / 409.6 ms**（wgpu headless，波动大；非应用代码） |
| 进程 → 窗口可见 | **921 ms（新二进制 Defender 首扫）/ 246 / 82 ms** |
| WorkingSet（可见后 8s） | **127.5 / 127.9 / 128.1 MB**（Argus 同机 128.3 MB） |
| Private Bytes（30s 空闲） | **101.3 MB** |
| 空闲 CPU（10s） | 18.12%（首轮预热）/ 6.25% / **0%**（稳定态） |

结论：应用内 view 合计 ≤17 ms、首帧 CPU ≤81 ms，**≤300 ms 的应用内首帧目标达成**；
headless `gpu init` 409–1450 ms 属框架/平台初始化，与应用代码无关，无法通过本壳优化，
不通过裁功能或去掉 Mica 换取数字。热启动 82 ms 与既有 64–81 ms 基线同档；首轮 921 ms
是未签名新二进制的 Defender 首扫。WorkingSet 与 Argus 128.3 MB 持平，稳定态空闲 CPU 为 0%。

## 6. 发版制品与门禁

## 6. 发版制品与门禁

| 门禁 | 结果 |
| --- | --- |
| Rune `scripts/check.sh` | `cargo fmt --check` 0、`clippy -D warnings` 0、**408 passed / 0 failed / 2 ignored** |
| Rune 对齐 | `check-rune-parity --release`：tools 46/46、版本 0.3.8、shortcuts 42/42、todo 0、release 20/20 |
| GPUI | fmt/clippy 0；**586 passed** |
| 根 workspace | fmt/clippy 0；**458 passed**（core 261 / runtime 83 / tauri 85 / 集成与 fixture 29） |
| Tauri 薄壳 | `cargo fmt --check` / `clippy -D warnings` / `check --locked` 全部 0 |
| 前端 | **191 文件 / 2222 用例通过**；lint 0 error、typecheck 0、改动文件 prettier 通过 |
| 生成物与台账 | `gen-gpui-catalog --check`、`gen-gpui-i18n --check`、`check-gpui-ledger --strict` 均 0（637/409/221） |
| 三壳报告 | 46/46 ×3；退出码 0；负向用例退出 1 |
| release | `cargo build --release --locked` 0（62m54s，79,185,408 B）；`package.mjs` + `verify-portable --require-clean` + 解压启动冒烟 |

制品为 `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip`、同名 `.sha256` 与
`dist/qraft-rune-sbom.cdx.json`；大小与 SHA-256 以最终 `dist/*.sha256` 为准。

## 7. 仍保留的边界

- macOS / Linux 真机发布、安装器签名 / 公证、NVDA / 讲述人验收仍按
  `docs/three-shell-external-validation.md` 执行；本轮仅把托管编译接线为诊断。
- Office 版式还原、Markdown WYSIWYG、编辑器 LSP / Minimap 维持既有决策；
  PDF 已支持页面位图、表单/标注与提取/合并。
- `json_repair` 分发臂为目录外死代码，按仓库规则只告警不删除。
- Argus 任务管理器业务页面不复刻；布局/目录以 Tauri 为基准，工艺与性能以 Argus 为基准。
