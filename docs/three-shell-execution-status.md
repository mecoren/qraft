# 三壳评估计划执行台账（2026-12-16）

> 对应评估报告 §7 改进计划；所有已完成项均有本地验证并在 `main` 上；外部阻塞项保持
> `BLOCKED`，不伪造 `PASS`。完整历史见 `.goal-loop-ledger.md`。

## 1. 逐项执行结果

| 计划项 | 状态 | 落地内容 | 验证 / 证据 | 提交 |
| --- | --- | --- | --- | --- |
| **P0-1 三壳同协议性能空载定稿** | **PARTIAL（环境阻塞）** | 2026-12-16 三次复测均受同机 Android 模拟器/后台进程影响（Load 62→40 / 15→23 / 65→100），未满足空载定稿条件；三次读数与负载写入 baseline；未改门禁 | `scripts/three-shell-perf.ps1 -Shell all -Rounds 3 -IdleSeconds 10` ×3；`performance-baseline.md`「三壳同协议 2026-12-16 复测」 | `f61a568` |
| **P0-2 报告口径统一** | **DONE** | 生成器更新 GPUI 栈/实时台账快照/边界文档；对比文档台账 700/405/162、工具行 343/262/14、Rune 总分 127/7.47、GPUI 第 32 轮资产与测试、PDF/Office 边界同步 | `three-shell-parity-report --check`、`check-gpui-parity` 18/18、`check-rune-parity --release` 23/23、ledger strict、外部声明门禁 | `397656a` |
| **P1-1 Rune PDF 多文档标签** | **DONE** | `PdfTab` 工作区快照、标签栏/合并标签/脏关闭确认/保存并关闭、同路径复用刷新、提取与合并新标签；渲染/表单/标注保存改走内存字节 | `cargo test` 475 passed / 2 ignored（+4 用例）、46 工具 headless 冒烟、fmt/clippy 0；`32-round39-verification.md` | `0256fbb` |
| **P1-2 可访问性与中文 IME 真机** | **BLOCKED（外部）** | 责任/条件/验收矩阵见 `docs/three-shell-external-validation.md` §6 | 无 NVDA 2024.4+/Microsoft 拼音真机；`check-three-shell-external` 仍 PASS 0 / BLOCKED 10 | 未提交（外部） |
| **P1-3 视觉回归 RMSE 矩阵** | **本地完成 / CI 已接线（待首次 runner 执行）** | 新增 `run-visual-matrix.ps1`；GPUI/Rune 各 3 页面 × 2 宽度（12 张），GPUI/Rune 尺寸覆盖环境变量与数据/偏好隔离；RMSE 像素循环改 C#；新增 `.github/workflows/visual-regression.yml`（自托管 `rune-dev` + Actions cache 基线 + 仅上传 rmse.json） | 固定本机基线复跑：GPUI 6 张 0%，Rune welcome/pdf 0%，editor 1.2593%/1.4517%，全部 ≤2.5%；`check-visual-rmse -SelfTest` 通过；workflow YAML 解析通过；`64-visual-matrix.md` | `e5a2a82` + `fcb1d83` |
| **P1-4 编辑器上游缺口** | **BLOCKED（上游）** | 登记上游 API 需求（`gpui-component` 滚动/绘制钩子、`rune-kit CodeEditor` 绘制钩子）与二选一验收 | 保持设置项“暂未生效”；无上游 API 无法在壳内落地 | 未提交（上游） |
| **P2-1 Office 版式/Markdown WYSIWYG** | **NON-GOAL（书面）** | 保持既有书面非目标；不投入开发 | 对比/README 不再声称追平；`04-capability-decision-table.md` | 既有 |
| **P2-2 启动收口** | **PARTIAL（同 P0-1）** | 保留启动阶段 trace；GPUI 入口 90% 在 `gpui::init`/平台建窗；Rune 空载复测见 §2 | GPUI 623–877ms / Rune 首帧 342.8–733.7ms（负载 15–100% 波动，非定稿）；新体积档同机 A/B 676 vs 715ms；未改 550ms/250ms 预算 | `f61a568` + `fcb1d83` |
| **P2-3 包体收口** | **DONE（zip/Setup target 达成；exe target ≤60MB 未达）** | GPUI 壳 `opt-level="s"` + 依赖 `2` + fat LTO：exe 70.01MB / zip **24.88MB ≤26** / Setup **18.03MB ≤20**（`65-size-profile.md`）；Rune 第 39 轮 pinned release：exe 70.43MiB / zip 27.05MiB / Setup 19.996MiB 均预算内 | `check-gpui-budgets`（exe 70.01/zip 24.88/installer 18.03MB）通过；`check-gpui-installer` OK；`verify-portable` 4/4；同机 A/B 首帧 676 vs 715ms 无回归（绝对 ≤550ms 待空载） | `212ca3d` + `fcb1d83` |
| **P2-4 Tauri 长会话 RSS** | **DONE** | 新增 `tauri-long-session.mjs`（CDP 驱动 12 工具 × 3 轮）；3 轮 36 次切换：启动空闲 564.39MB → 824.18/742.21/766.82MB，进程恒 7，挂载工具 DOM 恒 5 | 输出 `dist/tauri-long-session.json`；写入 `performance-baseline.md` / `tauri-webview-memory.md` | `f5a54a4` |
| **P0-3/P2-1 外部验证、平台/签名** | **BLOCKED（外部）** | `docs/three-shell-external-validation.md` §6 明确责任角色、外部条件与验收命令 | `check-three-shell-external` 结构/声明通过，PASS 0 / BLOCKED 10 | `154185b` |

## 2. P0-1 空载性能复测

三次尝试（每轮 3 次采样中位；`externalMs` 进程→窗口，`firstFrameMs` 应用首帧，`rssTreeMb` 全进程树，`idleCpuPct` 10s 单核口径）：

| 尝试 / 背景负载 | 壳 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct |
| --- | --- | ---: | ---: | ---: | ---: |
| A（Load 62→40） | Tauri | 110 | n/a | 572.23 | 1.25 |
| A | GPUI | 623 | 635 | 76.84 | 0.78 |
| A | Rune | 61 | 342.8 | 127.54 | 0 |
| B（Load 15→23） | Tauri | 64 | n/a | 569.29 | 0.47 |
| B | GPUI | 811 | 864 | 76.76 | 1.72 |
| B | Rune | 75 | 399.1 | 127.41 | 0 |
| C（Load 65→100） | Tauri | 64 | n/a | 563.58 | 0.62 |
| C | GPUI | 782 | 877 | 76.86 | 0.47 |
| C | Rune | 251 | 733.7 | 139.21 | 0.31 |

结论：外部 Android 模拟器/后台负载导致 LoadPercentage 剧烈波动（40–100%），三次结果不满足空载定稿条件；
Tauri 全树 563–572MB 稳定、Rune RSS 127–139MB、GPUI RSS 76.8MB 稳定；启动项留待真正空载窗口复测。
Rune 第 39 轮 release 新包已验证预算（exe 70.43MiB / zip 27.05MiB / Setup 19.996MiB，`verify-portable` 4/4）。

## 3. 总验证记录（2026-12-16）

```text
GPUI: cargo test --locked                631 passed / 0 failed
Rune: cargo test --locked (pinned 82bf8554) 475 passed / 0 failed / 2 ignored（连续两次）
静态门禁: check-gpui-parity 18/18；check-rune-parity --release 23/23；
          check-gpui-ledger --strict 通过；three-shell-parity-report --check 通过；
          check-three-shell-external 结构/声明通过（PASS 0 / BLOCKED 10）
视觉矩阵: 12 张 100%/80%，RMSE 全部 ≤2.5%（GPUI 6 张 0%；Rune editor 1.2593%/1.4517%）
Rune 发布物: pinned release 24m26s；verify-portable 4/4；installer 契约 OK；预算内
GPUI 体积档: exe 70.01MB / zip 24.88MB（≤26 target）/ Setup 18.03MB（≤20 target）；installer 契约 OK
Tauri 长会话: 3 轮 36 次切换；564.39→766.82MB（峰值 824.18MB）；mounted=5
```

## 4. 已知边界

- GitHub-hosted Windows runner 无交互式 GPU/桌面，完整视觉 RMSE 对比仍需自托管固定 runner；
- Authenticode/公证/NVDA/IME/macOS/Linux 真机属外部条件，未通过前所有文档保持“未全面对齐”口径；
- Office 版式、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/吸顶为书面非目标（或上游阻塞）。

## 5. Rune 第 40 轮快照升级（2026-12-17）

- 快照：上游 `anomalyco/rune` `dev` @ `03ac00b07da8efb1784bdbcd0d5440ad77a0eafa`（旧 `82bf8554`，1814 提交）；
  快照 lock sha256 `3175c964ae2c3a23e374f2bcdc92fe53b13b1e3bf6b45fdcea01a178fd795480`。
- 迁移：删除 5 个已不存在的 vendor 补丁；rune/rune-kit 特性按实际能力裁剪；`Cargo.lock` 7665→4958 行；
  SBOM 511 组件。布局回归（欢迎工具网格/设置主题网格）与 PDF 无头场景已修复并加测试。
- 验证：`check.sh` ×2 **480 passed / 0 failed / 2 ignored**；46 工具冒烟 ×2；parity `23/23`、GPUI `18/18`；
  release exe 72,517,632 B / zip 28,925,765 B（27.59 MiB ≤28）/ Setup 21,462,062 B（20.47 MiB，≤24MB 门禁）；
  `verify-portable` 4/4；静默安装→启动→卸载全清；性能受 Load=100% 污染未定稿（external 374ms / firstFrame 907.4ms /
  RSS 93.3MB / 空闲 CPU 0%）。验收文档：`prd/rune-migration/33-round40-verification.md`。

## 6. Rune 第 41 轮：最新快照续升与文档交互补齐（2026-12-17）

- 快照：上游 `anomalyco/rune` `dev` @ `bd58742468dd04ed8b70ebda00ab7fe9c0daefa5`（2026-12-17 06:12 +1100；
  接续第 40 轮 `03ac00b07`）；快照 lock sha256 `50dd94de6ecb66ee4caedaed3fb3d7f4696aa7364a9938ffbddb36def6a3b2c8`；
  本包 `Cargo.lock` 4958 行 / sha256 `26a6d02b…`，SBOM 511 组件。
- 配置：补入上游新默认性能/文本特性 `retained-paint` / `partial-damage` / `text-full`，保持
  `default-features = false` 裁剪、零 vendor 补丁与 fat LTO 发布档。
- 功能：Office 补齐**多文档标签**（同路径复用刷新、每标签工作表/幻灯片/Word 编辑态与单元格编辑矩阵快照、
  关闭相邻激活、`Ctrl+Tab`/中键关闭、激活自动滚入、右端打开按钮，内存字节编辑/保存）；PDF 标签补齐
  `Ctrl+Tab` 循环、Enter/Space 激活、中键关闭、自动滚入、图标/主色指示条、截断提示，PDF 工具条改为可换行
  修复低宽度裁切；搜索「全部替换」/文本命中与设置「清空历史/最近使用/导入偏好」补齐键盘与 role 语义；
  Office 虚拟列表脱离 `.growth` 父栈，消除 debug 整树重建警告。
- 验证：`check.sh` ×2 **483 passed / 0 failed / 2 ignored**；46 工具冒烟 ×2；parity `23/23`、GPUI `18/18`；
  新增 6 个回归用例（Office 多标签状态/关闭/渲染/点击、Office `Ctrl+Tab`、PDF 标签循环）；无头场景
  `welcome`/`settings`/`settings-tools`/`about`/`base64`/`editor`/`markdown-rich`/`json-tree`/`search`/`palette`/`history`/
  `extensions`/`pdf`/`office` 与 960×640 窄宽复拍通过；release 全量 39m10s（Select label 增量 17m33s）：
  exe 73,432,576 B（70.03 MiB）/ zip 29,340,193 B（27.98 MiB ≤28）/ Setup 21,770,066 B（20.76 MiB ≤24MB 门禁）；
  `verify-portable` 5/5、SBOM 511、静默安装→安装版启动→卸载全清；真窗标题 `Qraft` 响应、单实例第二进程退出、
  关闭退出码 0；性能 3 轮中位 external 107ms / firstFrame 304.9ms / RSS 90.04MB / 空闲 CPU 0%（负载 69%→77%，
  三项门禁满足但非空载定稿）。验收文档：`prd/rune-migration/34-round41-verification.md`。
- 第 42 轮（2026-12-17 收尾）：快照续升到上游 dev `1482c1f`（距 `bd587424` 189 提交；`Cargo.lock` 4979 行 /
  sha256 `1a2ad62f…`，快照 lock sha256 `64f6da8a…`）；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`
  0，`cargo test --locked` **483 passed / 0 failed / 2 ignored**，46 工具 headless 渲染通过，parity `23/23` / GPUI `18/18`；
  release 产物沿用第 41 轮。验收文档：`prd/rune-migration/35-round42-verification.md`。

## 7. Rune 第 43 轮：最新 dev 快照、无头渲染修复、CPU-first 渲染回退与 Markdown 工作区对齐（2026-12-18）

- 快照：上游 `anomalyco/rune` `dev` @ `3132d20358bb472e16cd4ce6f7a41a72ddcb7f39`（2026-12-18 21:30 +1100；
  会话初 `78e03cdc`，收尾时上游再前进 114 提交后续升；接续 `1482c1f`）；快照 `Cargo.lock` sha256 `961b066deeb73cb999a69833c4bbecbbdf93cf929bd321950cdd88841dab8012`；
  本包 `Cargo.lock` 5210 行 / sha256 `b9d3258861a39efd888a8456c4c42deec5cc80e67bc37eae6abaaf1c245373a6`。
- 适配：`main` 用 `rune::is_headless()` 让 `--snap/--tree/--script` 绕过单实例锁（CodeNomad 同款用法）；
  无头运行自动走不透明表面，修复透明窗口离屏截图全透明回归；诊断出新版 DX12 合成路径在本机 AMD 驱动（32.0.21045）上
  触发 `amdxc64.dll` 后台线程忙轮询（idle CPU ~100%），主窗口/popout 改为不透明 CPU-first（`CpuFirst::Only`，
  不加载 D3D12/AMD 驱动模块），debug idle CPU 0% / RSS 108MB。
- Markdown 工作区：多文档标签（固定/重命名/右键菜单/中键关闭/脏标签三选与固定标签二选确认/窗口关闭逐标签保存）、
  源码·分屏·预览三视图、五套预览主题（Qraft/GitHub/Newsprint/Pixyll/Night）、围栏感知大纲与跳转、统一状态栏、
  复制富文本/HTML 源码、安全内联 HTML 导出、中英示例文档、`Ctrl+N/W/Tab/Shift+S`、`prefs.json#markdownWorkspace`
  800ms 节流持久化（旧 prefs 兼容）；源码改用 `CodeEditor` 固定视口滚动，修复长文溢出以及大纲滚动沉底/工具条换行。
- 验证：`check.sh` ×2、46 工具冒烟 ×2、52 个无头场景（含 office docx 样例）渲染、`check-rune-parity --release` 23/23、
  `check-gpui-parity` 18/18、`three-shell-parity-report --check`；release 资产与性能读数见验收文档。
  验收文档：`prd/rune-migration/36-round43-verification.md`。


## 8. Rune 第 44 轮：最新 dev 快照、Tauri 工具选项对齐与响应式/拖放/键盘体验（2026-12-19）

- 快照：上游 `anomalyco/rune` `dev` @ `774adeacf458b523b9d0695702c178c8fe8b0125`（2026-12-19 05:40 +1100；
  会话初 `3132d20`，先升 `5b19093e`（+23 提交），收尾时上游再前进 38 提交后续升：含 `rune-kit` markdown 修复、
  控件特性门控、`ColorSpan` 快速路径、跨窗 ink cache 共享、tracked read frame 池化、UIA/NVDA 浏览模式与
  DX12/Vulkan/Metal encoders 池化、Markdown 流式代码块/文本换行等性能修复）；快照 `Cargo.lock` sha256
  `961b066deeb73cb999a69833c4bbecbbdf93cf929bd321950cdd88841dab8012`（与 `3132d20` 相同，未变依赖图）。
- 适配：`rune-kit` 新增启用 `menu`（标题栏/编辑器/侧栏/树/Markdown 标签右键菜单）、`shell-layout`（SplitPane）、
  `extra-widgets`（快捷键录制器等）特性；旧默认 `studio` 未引入。参考 CodeNomad/Darkline 的 rune 用法核对
  `rune::is_headless()`、`CpuFirst::Only`、按需特性裁剪与动效/减少动效/键盘可达性规则。
- Tauri 基准能力补齐：TOML 格式化器 3 项配置（缩进/等号对齐/键重排）透传；JSON↔CSV 补 `|` 分隔符、首行表头/类型推断/深展平；
  Cron 显式秒开关、上次执行时间、预览上限 100；IPv4 子网划分（新前缀 0–32，列出前 64 条）；正则 U/R 标志与 Java/C#/Go 代码生成；
  文本比较忽略行尾；列表比较默认忽略大小写与可选计数；YAML 压缩档文案/映射修正；颜色转换支持 auto/hex/rgb/hsl/hsv/cmyk/name；
  文件夹分析包含隐藏项与隐藏过滤；JSON 数组表格支持矩阵/首行表头/标量列/深展平；编辑器树与标签右键支持复制路径与在资源管理器显示；
  命令面板「在新窗口打开当前工具」。
- 布局与交互：修复 Markdown 900×640 / 800×600 下工具条孤行（恒定两行，窄宽文件动作收成图标）与源码编辑器视口溢出
  （源视口 353px 不再超出 360px 面板），窄宽大纲/分屏最小宽度收敛；新增整窗文件拖入反馈（`on_drop_hover_within` +
  目标工具提示 + `inert` 不拦截 drop）；所有 `role("button")` 控件补齐 `.press_on_return()` 键盘激活（含表格/树/标签/欢迎/标题栏/工具页）。
- 验证：`check.sh` ×2 **505 passed / 0 failed / 2 ignored**（+14 用例）；46 工具冒烟 ×2；52 场景 `1200×800` 与
  11 关键场景 `900×640` / `800×600` 全部退出 0 且 PNG 非空；`check-rune-parity --release` 23/23、`check-gpui-parity` 18/18、
  `three-shell-parity-report --check` 通过、`gen-gpui-i18n --check` 2342 keys 一致、外部验证声明门禁一致。
- 验收文档：`prd/rune-migration/37-round44-verification.md`（release/性能/真窗读数见该文档）。


## 9. Rune 第 45 轮：最新 dev 快照与 Tauri 能力差距收口（2026-12-19）

- 快照：上游 `anomalyco/rune` `dev` @ `e3e36f92e6fbe6f3664b979afe1c62edf5e1d8fa`（2026-12-19 09:40 +1100；
  相对上轮 `774adeac` +58 提交；`Cargo.lock` sha256 `2ded3887be8043f27bb86631d24e2bcef5d215ded294b826fb3f172f00a89649`）。
- 能力补齐：文本比较多文档标签/交换两侧/持久化；重复检测值/数量结果表、统计、去重写回、TSV 导出；文件夹分析结构化扫描报告与按文件分组搜索；
  编辑器本地文件历史（覆盖保存快照/列表/恢复/对比/清空）与标签对比基准/补丁导出；全局搜索配置字段索引、逐文件替换、每页 50 条分页；
  图片工具 Ctrl+V 剪贴板图片粘贴；单实例二次启动文件参数转发并聚焦已有窗口。
- 验证：最终快照下 `check.sh` ×2 **516 passed / 0 failed / 2 ignored**；46 工具冒烟 ×2；52 场景 `1200×800` 与 22 窄宽场景全部退出 0 且 PNG 非空；
  静态门禁 parity 23/23、GPUI 18/18、三壳报告、外部声明一致、i18n 2342 keys。
- 验收文档：`prd/rune-migration/38-round45-verification.md`（release/打包/性能读数见该文档 §4）。
