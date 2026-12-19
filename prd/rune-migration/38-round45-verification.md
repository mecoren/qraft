# Rune 第四十五轮验收：最新 dev 快照、Tauri 能力差距收口与生产交付

> 2026-12-19 · `desktop-rune` 0.3.8 · 基线 `main` @ `a2b2283`（`origin/main` 已同步；`feat/rune-round44` /
> `feat/mobile-cmp-v1.1` / `feat/mobile-cmp-v1.2` 均已合并进 `main`，无可合并分支）
> 快照：`anomalyco/rune` `dev` @ `e3e36f92e6fbe6f3664b979afe1c62edf5e1d8fa`（2026-12-19 09:40 +1100；
> 相对上轮 `774adeac` 共 58 提交；会话中随上游 `dev` 前进续升 `c3a545f4` → `efba191f` → `e3e36f92` 并固定该 commit）
> 快照 `Cargo.lock` SHA-256：`2ded3887be8043f27bb86631d24e2bcef5d215ded294b826fb3f172f00a89649`

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | rune / rune-kit 固定上游 `dev` 最新快照 `e3e36f92`（相对上轮 `774adeac` +58 提交：rune-runtime/rune-el FxHash 池化与 scratch 复用、DX12/Vulkan/Metal 资源合并、文本 ASCII 快路径与 GSUB 审计、Win32 IME 键盘布局修复、X11 IME 修饰键保留、ButtonSkin hover/pressed ink 与 FindBar tooltip/autofill、Markdown/Kit 性能等）；`fetch-rune-snapshot --check` 输出 commit 与 lock sha 一致 |
| 构建与测试 | 最终快照下 `check.sh`（fmt/clippy/test）×2 连续退出码 0：**516 passed / 0 failed / 2 ignored**；46 工具 headless 冒烟 ×2 通过（`every_tool_opens_and_renders`） |
| 无头与视觉 | 52 个 `SCENES` 场景 `1200×800` 全部退出 0 且 PNG 非空（52/52）；11 个关键场景 `900×640` / `800×600` 共 22 项全部通过 |
| 静态门禁 | `check-rune-parity --release` 23/23；`check-gpui-parity` 18/18；`three-shell-parity-report --check` 通过；`gen-gpui-i18n --check` 2342 keys 一致；`check-three-shell-external` PASS 0 / BLOCKED 10 且状态与声明一致；`git diff --check` 0 |
| 能力对齐 | 文本比较多文档标签/交换两侧/持久化；重复检测值/数量结果表、总计/不重复/重复统计、统计不重复开关、去重写回、复制表格、TSV 导出；文件夹分析扫描结构化报告（概览 + 扩展名/分类/文本指标/最大文件四页签）与按文件分组搜索；编辑器本地文件历史（覆盖保存前快照、列表/恢复新标签/对比当前/清空）、标签对比基准与对比（复用文本比较 + 补丁导出）；全局搜索配置字段索引、逐文件替换、文本分页；图片工具 Ctrl+V 剪贴板图片粘贴；单实例二次启动文件参数转发与聚焦已有窗口 |
| 生产交付 | 见 §4（release 构建 / 便携包 / NSIS / 复验 / 性能采样读数） |

## 2. 变更

### 2.1 快照升级

- `.refs/rune` 从 `774adeac` 续升到上游 `dev` 最新 `e3e36f92`（`c3a545f4` → `efba191f` → `e3e36f92`，共 58 提交）。
- `apps/desktop-rune/scripts/fetch-rune-snapshot.sh` 固定 commit 改为 `e3e36f92e6fbe6f3664b979afe1c62edf5e1d8fa`；
  `Cargo.toml` 注释、README、计划文档同步。
- `apps/desktop-rune/Cargo.lock` 因上游 `rune-kit-core` 增加对 `rune-core` 等内部依赖随之更新（+9 行依赖边），
  快照 `Cargo.lock` 指纹保持 `2ded3887…`。

### 2.2 Tauri 基准能力补齐

| 能力 | 变更 |
| --- | --- |
| 文本比较 | 多文档标签工作区（新建 `compare-N`/切换/关闭/自动标题派生/至少保留一标签）、交换 A/B 两侧；`prefs.json#compareWorkspace` 800ms 节流持久化并在首次打开时水合；`open_pair` 供文件历史与标签对比复用 |
| 重复检测 | 右侧输出改为值/数量结果表 + 总计/不重复/重复摘要；新增「统计不重复项」开关（关闭仅列重复项）；「去重」按当前策略写回输入并重算；复制表格与带 UTF-8 BOM 表头的 TSV 导出；保留既有去重策略/子串/忽略大小写/去空白选项 |
| 文件夹分析 | scan 模式结构化报告：文件/目录/总大小/耗时概览，扩展名、分类、文本指标（行/词/字符与跳过大文件/二进制计数）、最大文件四页签；search 模式按文件分组展示命中（路径 + 计数 + `L行:C列 摘要`），并保留原文本输出供复制；`looks_binary` 跳过 NUL 采样文件 |
| 编辑器 | 覆盖保存前将磁盘旧内容快照到本壳隔离 `file-history/`（`qraft_runtime::store::file_history::FileHistoryStore`，最多 20 版）；标签右键「历史版本」弹窗列表（时间/大小/版本序号）、恢复为带时间戳的新标签、与当前编辑对比（打开文本比较）、二次确认清空；标签右键「设为对比基准 / 与基准对比 / 取消」，对比结果复用文本比较双栏与补丁导出；大文件只读标签拒绝对比并提示 |
| 全局搜索 | 功能模式新增工具配置字段索引（匹配字段名，描述标注工具名 · 配置字段）；文本模式按编辑器标签分组展示命中并支持「替换此文件」；每页 50 条分页（上一页/下一页 + 页码，键盘导航跨页时自动跟随）；跨标签全部替换保留 |
| 图片工具/单实例 | 图片类工具（图片转换 / PNG 压缩 / 图片元数据 / 色盲模拟 / 二维码扫描模式）Ctrl+V 读取剪贴板图片并写入本壳数据目录 `clipboard.png` 后作为文件输入；`App::on_open_args` 接收二次启动参数，相对路径按调用方 cwd 解析，仅打开存在文件，无文件时 `focus()` 已有窗口 |

### 2.3 测试（505 → 516）

- `tools::tests`：重复检测结果表/统计/子串/去重、文件夹扫描与搜索结构化报告。
- `tools::compare::tests`：标签新建/切换/关闭/交换、`prefs.json` 水合、自动标题派生。
- `tools::editor::history_tests`：覆盖保存快照→历史弹窗→恢复新标签→对比当前→二次确认清空；标签对比基准→打开文本比较；测试用隔离历史目录并串行化避免并行竞态。
- `app_tests`：重复检测/文件夹报告卡片 headless 渲染；文本比较标签条与历史弹窗 headless 渲染；单实例参数相对路径转发与剪贴板工具门控；搜索字段索引/逐文件替换/分页状态重置。

## 3. 复现

```bash
cd apps/desktop-rune
bash scripts/fetch-rune-snapshot.sh --check        # commit e3e36f92 + lock sha 2ded3887…
bash scripts/check.sh                              # fmt + clippy -D warnings + test（516 passed / 2 ignored）×2
cargo test --locked every_tool_opens_and_renders   # 46 工具冒烟 ×2
cargo build --locked && cargo build --release --locked --no-default-features
cd ../.. && node scripts/check-rune-parity.mjs --release
node scripts/check-gpui-parity.mjs && node scripts/three-shell-parity-report.mjs --check
node scripts/check-three-shell-external.mjs && node scripts/gen-gpui-i18n.mjs --check
```

无头场景矩阵：`QRAFT_RUNE_DATA_DIR=<tmp> target/debug/qraft-rune.exe --snap <out>.png --scene <scene>`
（52 场景；`markdown-math` 加 `--realtime`）；窄宽矩阵设置 `QRAFT_RUNE_SNAP_SIZE=900x640` / `800x600`
覆盖 welcome、base64、json、markdown-tabs、markdown-preview、pdf、office、settings、about、compare、editor。

## 4. 交付与性能验证

### 4.1 构建、打包与安装校验

- release 构建：`cargo build --release --locked --no-default-features` 退出 0，耗时 **35m 37s**（fat LTO）；
  `qraft-rune.exe` **70,871,040 B（67.59 MiB）**，sha256 `b3d4f2c2af22b2b6658fd8a89c25535aa433f79b25b0dd2aac260bb206bfc29c`。
- 便携包（在干净 HEAD `a110a6d` 上 `node scripts/package.mjs`）：`dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip`
  **28,712,942 B（27.38 MiB ≤ 28 MiB 预算）**，sha256 `983e08a963b3c9d927cbc005d96824fdd4f3ebf298dae70987aa6c485ac452b8`；
  `verify-portable.mjs --require-clean` **5/5 OK**（SHA256、4/4 条目无目录壳、exe FileVersion 0.3.8、VERSION.txt 版本/git/rune 快照/rustc、
  SBOM 525 组件/serial 一致）。
- SBOM：`dist/qraft-rune-sbom.cdx.json` 170,991 B，CycloneDX 1.5，**525 组件**（与 lock 包数一致）。
- NSIS 安装器：`package-installer.ps1 -Version 0.3.8 -Arch Amd64 -Makensis <NSIS 3.11>`（本地无预装 makensis，使用临时目录
  从 tauri-apps/binary-releases 下载的 NSIS 3.11 便携包）退出 0 → `dist/Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe`
  **21,459,929 B（20.47 MiB ≤ 24MB 门禁）**，sha256 `4f1a28fc83e176351d6808ab3af100500c94c5ada881b6411d9424e01a0aca99`；
  `check-rune-installer.mjs` OK（扩展名 40 / ProgID `Qraft.Rune` / exe `qraft-rune.exe`）。
- 静默安装 smoke：`Setup.exe /S /D=<临时目录>` exit 0 → 目录含 `qraft-rune.exe`/`uninstall.exe`；隔离数据目录启动窗口标题
  **`Qraft`**；带文件参数启动第二实例约 **875ms** 内退出且主实例存活（单实例转发路径生效）；`uninstall.exe /S` exit 0 →
  安装目录已删除且 `HKCU\Software\cn.wait.qraft.rune` 不存在。

### 4.2 性能采样（`scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`）

机器：AMD Ryzen 5 3600 6-Core / 31.9GB / Windows；采样时间 2026-12-19 08:14；`dist/rune-perf-round45-final.json`；
采样时同机存在并行会话遗留的高负载进程（`LoadPercentage` 前 100% / 后 99%），不宣称空载定稿。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 341 | 66.8 | 86.49 | 0 | 1 |
| 2 | 260 | 66.9 | 86.43 | 0 | 1 |
| 3 | 184 | 78.6 | 87.15 | 1.41 | 1 |
| 中位 | **260** | **66.9** | **86.49** | **0** | 1 |

- 三项门禁（firstFrame ≤550ms / RSS ≤100MB / idle CPU ≤1%）按中位数全部满足；第 3 轮 idle 1.41% 为系统 100% 负载下尖峰；
  本轮另两次采样在同机并行重负载下出现 36%/48%/78% 尖峰（`rune-perf-round45-retry.json` / `retry2.json`，其中 retry2 中位
  firstFrame 66.1ms / RSS 69.72MB / idle 0.47% 也通过），单独手动测量 release 进程 10s 空闲 CPU **0%**、RSS **86.27MB**。
- 便携 zip 27.38 MiB（≤28）、NSIS 安装器 20.47 MiB（≤24MB）均在预算内。

## 5. 边界与未关闭审计项（如实登记）

- 编辑器本地历史与标签对比已落地；对比复用文本比较工具而非编辑器内嵌 Diff 视图。
- 全局搜索「锚点高亮」以逐行命中底色高亮 + 键盘导航滚动到可见实现，未做字段级配置锚点定位；分页为固定每页 50 条。
- 设置面板按 Linear 重构保持「跟随系统/亮色/暗色 + 固定 indigo」，不恢复 7 主题网格/自定义取色/字号字重偏好（README 已校正）。
- 既有书面边界不变：Office 版式还原、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/吸顶、PDF CMap/CJK、仅 Windows x64、
  Authenticode/公证/NVDA/IME 真机外部阻塞（`check-three-shell-external` 仍 PASS 0 / BLOCKED 10）。
- 上游 `dev` 为持续移动目标：本轮 release 固定 `e3e36f92`；交付前如上游继续前进，不重建以保持源码与制品一致。
