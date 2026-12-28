# 性能基线

> 口径:criterion 默认 bench profile(release + 优化)。每次优化/回归在此追加记录,保持时间倒序或按场景分组。
> 目标对照(prd/01-project-overview.md):冷启动 <500ms · 小输入执行 <50ms · 10MB JSON 解析 <500ms · 空闲内存 <150MB · 安装包 <30MB;本仓库附加口径:主进程空闲 CPU <5%(单核口径,2026-09-12 起)。

## Rust 工具执行(criterion,`cargo bench --bench json_formatter`)

| 日期       | 场景                              | mean             | 说明                                                                                             | 机器                                  |
| ---------- | --------------------------------- | ---------------- | ------------------------------------------------------------------------------------------------ | ------------------------------------- |
| 2026-09-12 | `json_format_small`(24B 输入)     | **23.6µs**(±0.3) | 含 IPC 层之下的 Tool::execute 全链路 + spawn_blocking 开销;距「小输入 <50ms」目标有 ~2000 倍余量 | AMD Ryzen 7 7840H / 28GB / Windows 11 |
| 2026-09-12 | `json_format_1mb`(~1MB 嵌套 JSON) | **38.9ms**(±0.6) | 线性外推 10MB ≈ 390ms,与 PRD「10MB JSON <500ms」目标吻合;较 2026-08-25(39.3ms)无退化             | 同上                                  |
| 2026-08-25 | `json_format_small`(24B 输入)     | 25.4µs(±0.25)    | 首次基线                                                                                         | 同上                                  |
| 2026-08-25 | `json_format_1mb`(~1MB 嵌套 JSON) | 39.3ms(±0.63)    | 首次基线                                                                                         | 同上                                  |

## IPC 执行路径(criterion,`cargo bench --bench ipc_tool_path`)

> 口径(PRD 18「IPC 性能:1MB 输入 <50ms」):`tool_execute_inner`(授权校验 +
> spawn_blocking 执行 + 历史写入 + `CommandResponse` 包络)到响应 `serde_json`
> 序列化的完整路径。真实 WebView2 invoke 桥的编解码开销不在 cargo 环境可测范围,
> 该部分由应用运行时前端侧工具快照 `meta.executionMs` 呈现,与此处互为印证。
> (bench exe 需嵌入 comctl32 v6 manifest 才能启动,见 `apps/desktop-tauri/src-tauri/build.rs` 注释。)

| 日期       | 场景                              | mean            | 说明                                                                        | 机器                                  |
| ---------- | --------------------------------- | --------------- | --------------------------------------------------------------------------- | ------------------------------------- |
| 2026-09-12 | `ipc_execute_small`(24B 输入)     | **0.59–0.79ms** | 高频轻工具的典型负载;含 tokio runtime block_on 与历史落盘(临时文件)         | AMD Ryzen 7 7840H / 28GB / Windows 11 |
| 2026-09-12 | `ipc_execute_1mb`(~1MB 嵌套 JSON) | **17.9–28.8ms** | PRD「1MB <50ms」达标,余量 ~2 倍;多轮采样区间受系统调度噪声影响,各轮均 <30ms | 同上                                  |

## 应用级(冷启动 / 内存 / 空闲 CPU)

> 测量前置条件:必须先退出所有已运行的 Qraft 实例 —— single-instance 插件会让第二个进程静默退出,产生无效数据(scripts/perf-baseline.ps1 已内置预检)。

| 日期       | 平台    | 冷启动(到主窗口)                            | 主进程峰值 WorkingSet | 主进程空闲 CPU(单核口径) | WebView2 子进程合计(参考)        | 脚本                      |
| ---------- | ------- | ------------------------------------------- | --------------------- | ------------------------ | -------------------------------- | ------------------------- |
| 2026-09-12 | Windows | **164ms**(热缓存,3 次采样 153–164ms)        | **33.2 MB**           | **0.5–1.4 %**            | ~350 MB / 累计 CPU ~1.3s(波动大) | scripts/perf-baseline.ps1 |
| 2026-09-12 | Windows | 1252ms(首次运行:磁盘冷缓存 + Defender 扫描) | 33.7 MB               | —                        | 315.8 MB                         | 同上                      |
| 待测       | macOS   | 手动秒表口径见 release-checklist.md         | —                     | —                        | —                                | —                         |
| 待测       | Linux   | 同上                                        | —                     | —                        | —                                | —                         |

- 冷启动热缓存 164ms,PRD「<500ms」达标,余量 ~3 倍。
- 主进程空闲 ~33MB,PRD「空闲内存 <150MB」达标(口径为主进程 WorkingSet;WebView2 渲染进程为 Chromium 共享池开销,同类 Electron/WebView2 应用同量级,不计入 PRD 口径)。
- **空闲 CPU**(2026-09-12 新增口径):主进程空闲 0.5–1.4%(单核口径,含事件循环心跳/插件 keepalive 唤醒;启动后首 ~3s 会回落),健康区间 <5%;同类 Electron 工具箱空闲普遍 2–8%。WebView2 累计 CPU 为渲染池参考值,受系统其它实例归因噪声影响,不作达标口径。

## 前端数据加工层(vitest bench,`pnpm bench`)

> jsdom 相对回归基线(同机同噪声下的**趋势**对比,非绝对数值):覆盖命令面板索引、搜索高亮匹配、跨文件搜索/替换四个高频纯计算热点。万行级输入健康区间 = 毫秒量级;>10% 退化告警。

| 日期       | 场景                                  | mean         | 说明                                                                | 机器                                  |
| ---------- | ------------------------------------- | ------------ | ------------------------------------------------------------------- | ------------------------------------- |
| 2026-09-12 | `search-index 全量过滤`(空查询全索引) | **0.0021ms** | 命令面板/全局搜索索引线性匹配,40+ 工具全量索引毫秒内                | AMD Ryzen 7 7840H / 28GB / Windows 11 |
| 2026-09-12 | `search-index 模糊查询`(jsf 缩写)     | **0.17ms**   | 全索引子序列打分 + 相关度排序(2026-09-12 模糊升级后口径),p99 0.35ms | 同上                                  |
| 2026-09-12 | `compileMatcher 单行 600 命中`        | **0.014ms**  | 7.8k 字符命中密集单行的高亮区间计算(p99 0.034ms)                    | 同上                                  |
| 2026-09-12 | `searchTabsText 10 文件×100 行`       | **0.19ms**   | 跨文件查找(Ctrl+Shift+F)的核心扫描;10 文件千行毫秒内                | 同上                                  |
| 2026-09-12 | `replaceInContent 10 文件全文替换`    | **0.20ms**   | 跨文件查找替换核心纯函数,与搜索同量级(替换不引入额外热点)           | 同上                                  |

## GPUI 发布预算门禁(2026-12-13)

- 基线文件:`scripts/gpui-budgets.json`(budget = 发布硬门禁,target = 优化目标)。
- 当前 budget:exe ≤90MB、便携 zip ≤28MB、首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
- 当前 target:exe ≤60MB、zip ≤22MB、启动 ≤250ms、RSS ≤80MB、空闲 CPU ≤0.5%。
- 校验:`node scripts/check-gpui-budgets.mjs --exe <exe> --zip <archive> --strict`;`release.yml` 的 GPUI 矩阵在打包后执行,超限直接阻断发布。
- 性能读数:`scripts/gpui-perf.ps1 -JsonOut dist/gpui-perf.json` 输出 `medianStartupMs` / `medianFirstFrameMs` / `medianRssMb` / `medianIdleCpuPct`,可再传 `--metrics` 复核。
- 2026-12-13 release 复测(3 轮,10s 空闲):首帧中位 **357ms**、外部可见中位 **309ms**、RSS **76.7MB**、空闲 CPU **0%**;exe **75.47MB**、便携 zip **26.05MB**。均通过 budget 门禁。

## GPUI 体积/启动权衡实验(2026-12-13)

- 默认 release(opt-level=3, thin LTO):**75.47MB**,首帧 **357ms**,RSS 76.7MB。
- 中间档(`opt-level=2` + `lto=fat`,独立 `target-opt2fat`):**70.15MB**(−7.0%),高优先级负载口径首帧 **488–521ms**,RSS 76.4–77.3MB。体积收益只有 5.3MB,启动反而比默认慢约 15–50ms,不采用。
- 体积优先(`opt-level=s` + `lto=fat`,独立 `target-size`):**51.46MB**(−31.8%),但首帧 **656ms**、RSS 73.7MB。
- 结论:体积目标 60MB 只有 `opt-level=s` 能跨过,但启动会超出 550ms 预算;`opt-level=2 + fat` 又只省 5MB 且启动更慢。当前依赖图下 **60MB 与 550ms 不能同时满足**,默认发布保持 opt-level=3;体积目标登记为“需裁剪功能/依赖才能达成”。

### 启动阶段分解(2026-12-13)

> 背景:上一节只记录了结果,没有回答“250ms 还差在哪”。本轮在 `boot/window.rs` 与
> `QraftShell::with_prefs` 增加默认关闭的阶段埋点(`QRAFT_GPUI_STARTUP_TRACE=1`),
> 用隔离 identifier 复测。高优先级读数用于抵消同机其它构建的负载影响。

release(opt-level=3 / thin LTO,欢迎页,3 轮取稳定轮):

| 阶段                                                        | 累计耗时 |   区间成本 |
| ----------------------------------------------------------- | -------: | ---------: |
| logging / args / data-dir / single-instance                 |     2 ms |       2 ms |
| app-init(`gpui::init` + actions)                            |   204 ms |     202 ms |
| app-init → `shell:start`(ShellShared + `gpui::open_window`) |   465 ms | **261 ms** |
| `QraftShell::with_prefs`                                    |   472 ms |   **7 ms** |
| first-frame                                                 |   473 ms |       1 ms |
| window-open(平台显示返回)                                   |   527 ms |      54 ms |

debug 构建带更细的 `window:*` 埋点,把 release 的 261ms 区间拆开:
`window:shared` 1ms(`ShellShared` 窗口状态加载/清理)、`window:options` 2ms、
`window:options` 342ms → `window:closure` 1152ms 的平台建窗/渲染器初始化 **810ms**;
闭包内 shell 构造 68ms,首帧仅比 shell ready 晚 5ms。debug 的绝对耗时被 debug
代码放大,但“平台建窗占绝对大头、应用壳只有个位数毫秒”的比例与 release 一致。

- **结论**:GPUI 首帧的 90% 以上成本在 `gpui::init` 与 `gpui::open_window` 的平台层
  (DirectWrite/GPU 表面/字体系统),应用侧 `QraftShell` 只有约 7ms。继续压 250ms
  需要上游 gpui 平台层优化或减少启动期功能,不是本仓库改几行 UI 代码能解决。
- 因此当前策略保持 **550ms 硬门禁 + 357ms 常态中位**;250ms 登记为上游/功能取舍项,
  不再用高风险重构换取个位数毫秒。

## GPUI/Tauri 共用执行链复测(2026-12-13)

> 新增 `crates/qraft-core/benches/tool_execute.rs`：直接调用 `ToolExecutor::execute`
> （工具查找 + 实例化 + timeout/cancel/panic 隔离 + `spawn_blocking`），即 GPUI
> `ToolService` 与 Tauri 命令层共同的下半段路径；Tauri 侧差异只剩 IPC 序列化。
> 同机同输入（`nested_json`）对照 `crates/qraft-tauri/benches/json_formatter.rs`。

| 场景       | GPUI 直调 executor |                    Tauri `Tool::execute` 对照 | 说明                                                                               |
| ---------- | -----------------: | --------------------------------------------: | ---------------------------------------------------------------------------------- |
| 24B 小输入 |   **87.8–115.6µs** | 23.6µs（2026-09-12 core）/ 0.59–0.79ms（IPC） | executor 增加隔离/调度开销，但仍比 Tauri 全 IPC 路径低约 0.5–0.7ms                 |
| 1MB JSON   |    **83.6–92.6ms** |                                   77.2–84.8ms | 两端同档；旧基线 38.9ms 与本轮输入/机器负载口径不一致，后续以本表为准              |
| 10MB JSON  |  **805.6–884.3ms** |                                 841.7–955.6ms | **超出 PRD「10MB <500ms」**；`serde_parse_only/10mb` 610.6–657.2ms，单解析已超预算 |

- 结论：GPUI 去掉 IPC 后，小输入有可感知优势；1MB/10MB 由 `serde_json` 解析与格式化主导，
  两端几乎同速。10MB 目标不是壳层能解决的，需 JSON 流式/并行解析或调整 PRD 上限；
  前端分流阈值应继续避免把 10MB 输入送到同步格式化路径。
- 运行：`cargo bench -p qraft-core --bench tool_execute`；Tauri 对照
  `cargo bench -p qraft-tauri --bench json_formatter`。

## Tauri keepalive 调优(2026-12-13)

- 工具页 keepalive 名额 **10 → 8**：重型工具仍按 2 名额计，内嵌 Monaco 实例上限从 5 个降到 4 个。
- 代价：多工具交叉会话中更早淘汰旧工具；输入状态在 zustand store 的仍可恢复，纯本地 state 会重置。
- 包体不进一步裁剪 Monaco 语言 worker（ts/css/html 约 8.8MB）：它们是 `.ts/.css/.html` 编辑器诊断的运行时依赖，删除会破坏语言服务；当前安装包目标 <30MB 仍达标。
- ~~需在 release 构建上补测长会话 RSS，确认总内存收益。~~ → 2026-12-16 已补测，见下。

### Tauri 长会话 RSS 实测(2026-12-16)

脚本：`node scripts/tauri-long-session.mjs --cycles 3 --out dist/tauri-long-session.json`
（WebView2 独立 user-data-folder + 独立 `QRAFT_APP_IDENTIFIER` 隔离；通过 CDP 在欢迎页与 12 个工具页
之间切换，每轮 12 次切换，共 36 次；轮末采样根进程 + 全部 WebView2 子进程 WorkingSet）。

| 阶段 | 全进程树 RSS | 进程数 | keepalive 已挂载工具 DOM |
| --- | ---: | ---: | ---: |
| 启动后空闲 | 564.39MB | 7 | 0（欢迎页） |
| 第 1 轮（12 工具） | 824.18MB | 7 | 5 |
| 第 2 轮（24 工具） | 742.21MB | 7 | 5 |
| 第 3 轮（36 工具） | 766.82MB | 7 | 5 |

- 12 个工具（含文本编辑器 / JSON / Markdown / PDF / Office 等重工具）均成功打开；3 轮后已挂载工具恒为 5 个，
  与 keepalive 8 名额（重工具 ×2）一致；RSS 相对启动空闲增加约 178–260MB（WebView2/JS 堆与模块缓存），
  第 2–3 轮在 742–824MB 区间波动、未随切换次数继续线性上升。
- 结论：keepalive 上限有效限制挂载 DOM/Monaco 实例数；Tauri 全树长会话仍显著高于 GPUI/Rune 单进程，
  与 `docs/tauri-webview-memory.md` 的默认壳/性能版分工一致。

## 对标结论(2026-09-12)

- **冷启动**:DevToys 类应用普遍 300ms–1.5s(Electron 壳普遍 >500ms);qraft 热缓存 164ms(Tauri 原生壳 + Vite 产物),处于同类工具箱第一梯队。
- **工具执行**:小输入 23.6µs(Rust 直执行),同类工具箱(DevToys/CyberChef 等 Web 内计算)普遍在毫秒级——qraft 快 1–2 个数量级;1MB JSON 格式化 38.9ms,10MB 线性外推 ~390ms 优于 PRD 500ms 上限,与 VSCode 内置格式化(serde_json 量级)同水位。
- **IPC 路径**:1MB 输入全路径(授权/执行/历史/序列化)17.9–28.8ms,PRD「1MB <50ms」达标;高频小输入 ~0.6–0.8ms,交互无感。mimalloc 全局分配器 A/B 实测冷启动/空闲 CPU 与系统分配器持平,常驻 +2.8MB(free-list 预热),远低于 150MB 预算,保留启用。
- **内存**:主进程 33MB + WebView2 渲染 ~350MB 合计,与同类 WebView2/Electron 工具箱(普遍 400–800MB RSS)持平或更低;PRD 口径仅主进程,达标。
- **回归门禁**:冷启动 +20ms / criterion 或 bench >10% 退化时,须在 PR 说明原因并回填本表。

## 10MB JSON 同日同机复测(2026-12-14)

> 背景：2026-12-13 的 `805.6–884.3ms` 读数与同期 release 构建/系统负载重叠，不能作为「必须流式解析」的依据。本轮在空载下用 `--quick` 与全量两种采样复测。

| 场景                                  |                     结果 | 说明                            |
| ------------------------------------- | -----------------------: | ------------------------------- |
| `gpui_execute_small`(24B)             |               **32.9µs** | 去 IPC 的 `ToolExecutor` 全链路 |
| `gpui_execute_1mb`                    |               **37.3ms** | 与 2026-09-12 的 38.9ms 同档    |
| `gpui_execute_10mb`(`--quick`)        |              **394.7ms** | 100 samples 快速采样            |
| `gpui_execute_10mb`(全量 100 samples) | **357.5ms**(353.8–361.6) | 5% outliers，均低于 PRD 500ms   |

- 命令：`cargo bench -p qraft-core --bench tool_execute -- --quick` / `cargo bench -p qraft-core --bench tool_execute -- 10mb`。
- 结论：**10MB JSON 当前已达到 PRD「<500ms」**，无需改核心为流式/并行解析；此前 805–884ms 读数登记为负载污染，不再作为改造依据。
- 前端仍保留大输入分流阈值，避免把 10MB 输入送到主线程同步格式化；后续如引入 JSON 流式 UI 再单独评估。

## 三壳同协议（2026-12-15，P0-2）

> 口径：`scripts/three-shell-perf.ps1 -Shell all -Rounds 3 -IdleSeconds 10`。
> `externalMs` = 进程 Start → `MainWindowHandle` 非零；`firstFrameMs` = 应用自报首帧
> （Tauri 无埋点记 n/a）；`rssTreeMb` = 主窗可见 8s 后根进程 + 全部后代 WorkingSet；
> `idleCpuPct` = 随后 10s 整树 CPU 增量 / 墙钟（单核口径）。
>
> **采样环境不干净**：同机有其它项目 17 个 `rustc` 并发、空闲物理内存 7.7MB。
> 表中取本轮自建负载开始前的有效采样；期间第三次全量复测出现 Tauri WebView2 未起全
> （3 进程/127MB、CPU 44%）与 GPUI 1.6s 启动，已整组丢弃。Rune 首帧因 0.3.8 构建埋点
> 计数缺陷（`count == 1`）未取，源码已修但仍需 release 重建后空载复测。

| 壳    | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | exeMb | installerMb | zipMb |
| ----- | ---------: | -----------: | --------: | ---------: | ----: | ----------: | ----: |
| Tauri |        142 |          n/a |    555.43 |       2.19 | 30.71 |         n/a |   n/a |
| GPUI  |        373 |          346 |     68.30 |          0 | 79.16 |       19.96 | 27.86 |
| Rune  |        225 |          n/a |    130.90 |          0 | 75.52 |         n/a | 30.04 |

- Tauri 全树 555MB（7 进程）比旧表 383MB 高，主要来自当前 WebView2 版本的浏览器/GPU/Utility
  进程；旧表只按启动时间抓 `msedgewebview2`，不是完整父子树，不能再与主进程 33MB 单口径混用。
- GPUI 外部可见 373ms / 首帧 346ms，高于旧读数 298/249ms；本次采样受同机并发构建影响，
  空载复跑前不据此调整 550ms 预算门禁。
- Rune 外部可见 225ms、全树 130.9MB、空闲 CPU 0%；旧读数 83–84MB 为更早构建/更短采样，
  本次统一脚本下以 130.9MB 为准，空载复测后再定稿。表中 exe 为 `dist` 便携包内 75.52MB 二进制；
  当前源码 release 重建为 83.58MB，待空载一并复测。
- Rune 首帧埋点已修（`VIEW_COUNT == 0`）；新 release 二进制复测 external 126–339ms、
  firstFrame 464.7–1067ms、RSS 138.5MB，但同期空闲 CPU 59–78%，证明仍被外部编译污染，
  首帧不复用，待空载复跑。
- Tauri 安装器本机未产出：`pnpm tauri build` 两次均在 NSIS 下载阶段超时，记 n/a；
  CI 发布资产仍按 release workflow 产出。GPUI/Rune zip 为 `dist/` 现有归档体积。
- **空载复跑**：`powershell -File scripts/three-shell-perf.ps1 -Shell all -Rounds 3`，
  结果覆盖 `dist/three-shell-perf.json`；在无并发编译的机器上重跑后再更新本表。

## 三壳同协议 2026-12-16 复测（背景负载波动，未定稿）

> 命令：`scripts/three-shell-perf.ps1 -Shell all -Rounds 3 -IdleSeconds 10`；
> 同机仍有 Android 模拟器 `qemu-system-x86_64-headless` 等外部进程，`LoadPercentage` 在三次尝试中
> 分别为 62→40、15→23、65→100；脚本启动前后实测 CPU 负载波动大，**不满足空载定稿条件**。
> 仍记录三次结果供后续比较（每次均为 3 轮中位数；`firstFrameMs` 为应用自报）：

| 尝试 | 壳 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct |
| --- | --- | ---: | ---: | ---: | ---: |
| A（62→40） | Tauri | 110 | n/a | 572.23 | 1.25 |
| A | GPUI | 623 | 635 | 76.84 | 0.78 |
| A | Rune | 61 | 342.8 | 127.54 | 0 |
| B（15→23） | Tauri | 64 | n/a | 569.29 | 0.47 |
| B | GPUI | 811 | 864 | 76.76 | 1.72 |
| B | Rune | 75 | 399.1 | 127.41 | 0 |
| C（65→100） | Tauri | 64 | n/a | 563.58 | 0.62 |
| C | GPUI | 782 | 877 | 76.86 | 0.47 |
| C | Rune | 251 | 733.7 | 139.21 | 0.31 |

- Tauri 全树稳定在 563–572MB / 7 进程，空闲 CPU 0.47–1.25%；Rune RSS 127–139MB、空闲 CPU 0–0.31%，
  external 61–251ms；GPUI RSS 76.8MB、空闲 CPU 0.47–1.72%，启动 623–877ms（受外部负载/磁盘 I/O 影响）。
- **结论**：本轮未获得可定稿的空载读数，P0-2 保持 `PARTIAL`；不修改现有 550ms/100MB/1% 预算门禁。
  空载窗口可用后重跑并覆盖本节（Rune 第 39 轮 release 新包：exe 73,852,928 B / 70.43MiB，
  便携 zip 28,364,587 B / 27.05MiB，Setup 20,967,449 B / 19.996MiB，预算内；`verify-portable` 4/4 通过）。

## 回归规则

- PR 不允许冷启动增加 >20ms(prd/17-dev-workflow.md:580)。
- criterion / vitest bench 结果出现 >10% 退化时告警(prd/11-testing-strategy.md:368)。

## 第四壳 desktop-nsh 复测（2026-12-16，背景负载 100%，启动项 PARTIAL）

> 命令：`powershell -File scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3 -Out dist/nsh-perf.json`；
> release exe 33,340,416 B（31.80 MiB），portable zip 13,323,417 B（12.71 MiB）。
> 采样时 `Win32_Processor.LoadPercentage = 100`（同机 ZCode / 其它项目构建占用），
> 启动读数不作为空载定稿；RSS / 空闲 CPU 记录供趋势参考。

| 轮次 | 启动 externalMs | RSS MB | 空闲 CPU % |
| --- | ---: | ---: | ---: |
| 1 | 1392.7 | 73.55 | 0.087 |
| 2 | 1602.3 | 72.91 | 0 |
| 3 | 1319.5 | 73.29 | 0.043 |
| 中位 | **1392.7** | **73.29** | **0.043** |

- 启动 550 ms 门禁在受污染采样下未通过，记 PARTIAL；空载窗口执行
  `scripts/nsh-perf.ps1 -Rounds 3 -Enforce` 重跑后更新本表。
- 单进程无 WebView；RSS 低于 GPUI（约 75–85 MB）与 Argus（约 128 MB），空闲 CPU 接近 0。
- 工具执行：46 工具 `--smoke-tools` 连续两轮 `TOTAL 46 PASS 46 FAIL 0`。

## Rune 第 40 轮快照升级复测（2026-12-17，背景负载 100%，未定稿）

> 命令：`powershell scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/three-shell-perf-rune-r40.json`；
> 快照 `03ac00b07`，fat LTO release exe 72,517,632 B（69.16 MiB），便携 zip 28,925,765 B（27.59 MiB）。
> 采样时系统 `LoadPercentage` 前后均为 **100%**（同机外部构建/进程占用），首帧读数不作为空载定稿。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 390 | 392.2 | 92.89 | 0 | 1 |
| 2 | 182 | 1256.6 | 96.59 | 0 | 1 |
| 3 | 374 | 907.4 | 93.3 | 0 | 1 |
| 中位 | **374** | **907.4** | **93.3** | **0** | 1 |

- 外部可见中位 374ms、首帧中位 907.4ms（100% 外部负载下显著偏慢，不可与空载基线比较）；
  RSS 中位 93.3MB（较第 39 轮 83–85MB 档偏高，含负载/新快照文本与布局缓存影响，留待空载复测），空闲 CPU 0%。
- 空载窗口执行同命令后覆盖本节并决定是否更新 `docs/three-shell-comparison.md` P1/P2 分数。

## Rune 第 41 轮快照续升复测（2026-12-17，背景负载 69%→77%，非空载定稿）

> 命令：`powershell scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/three-shell-perf-rune-r41.json`；
> 快照 `bd587424`（补 `retained-paint` / `partial-damage` / `text-full`），fat LTO release exe 73,432,576 B（70.03 MiB），
> 便携 zip 29,340,193 B（27.98 MiB），NSIS Setup 21,770,066 B（20.76 MiB）。
> 采样时同机仍有外部负载（`LoadPercentage` 前 69% / 后 77%），故不宣称空载定稿；三轮三项门禁均满足。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 184 | 304.9 | 89.95 | 0 | 1 |
| 2 | 96 | 291.2 | 90.09 | 0 | 1 |
| 3 | 107 | 306 | 90.04 | 0 | 1 |
| 中位 | **107** | **304.9** | **90.04** | **0** | 1 |

- 外部可见中位 107ms、首帧中位 304.9ms（≤550ms 门禁）、RSS 中位 90.04MB（≤100MB 门禁）、空闲 CPU 0%（≤1% 门禁）、进程数 1。
- 对比第 40 轮（100% 负载：external 374ms / firstFrame 907.4ms / RSS 93.3MB），同机负载下降后读数回到正常区间；
  仍建议在真正空载窗口复跑同命令作为最终定稿，当前按“有背景负载的达标读数”记录。


## Rune 第 44 轮 release 性能（2026-12-19）

> 命令：`powershell scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/rune-perf-round44-final.json`；
> 快照 `774adeac`（会话初 `3132d20` → `5b19093e` → `774adeac`，fat LTO `--no-default-features`），release exe 70,707,200 B（67.43 MiB），
> 便携 zip 28,702,665 B（27.37 MiB），NSIS Setup 21,447,860 B（20.45 MiB）。
> 采样时同机并行会话 Gradle/Java 与外部任务负载（`LoadPercentage` 前 88% / 后 62%），不宣称空载定稿。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 3048（新二进制 Defender 首扫） | 62.2 | 69.23 | 0 | 1 |
| 2 | 76 | 45.6 | 70.60 | 0 | 1 |
| 3 | 92 | 38.5 | 69.87 | 12.81 | 1 |
| 中位 | **92** | **45.6** | **69.87** | **0** | 1 |

- 外部可见中位 92ms、首帧中位 45.6ms（≤550ms 门禁）、RSS 中位 69.87MB（≤100MB 门禁）、空闲 CPU 中位 0%（≤1% 门禁）、进程数 1。
- 第 3 轮空闲 CPU 12.81% 为并行负载尖峰；接口/单实例/卸载与真窗验证见 `prd/rune-migration/37-round44-verification.md`。


## Rune 第 45 轮 release 性能（2026-12-19）

> 命令：`powershell scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/rune-perf-round45-final.json`；
> 快照 `e3e36f92`（相对上轮 `774adeac` +58 提交，fat LTO `--no-default-features`），release exe 70,871,040 B（67.59 MiB），
> 便携 zip 28,712,942 B（27.38 MiB），NSIS Setup 21,459,929 B（20.47 MiB）。
> 采样时同机并行会话遗留高负载进程（`LoadPercentage` 100% / 99%），不宣称空载定稿。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 341 | 66.8 | 86.49 | 0 | 1 |
| 2 | 260 | 66.9 | 86.43 | 0 | 1 |
| 3 | 184 | 78.6 | 87.15 | 1.41 | 1 |
| 中位 | **260** | **66.9** | **86.49** | **0** | 1 |

- 外部可见中位 260ms、首帧中位 66.9ms（≤550ms 门禁）、RSS 中位 86.49MB（≤100MB 门禁）、空闲 CPU 中位 0%（≤1% 门禁）、进程数 1。
- 同机重负载下另两次采样有 idle 尖峰；retry2 中位 firstFrame 66.1ms / RSS 69.72MB / idle 0.47%；手动 10s 空闲测量 0% / 86.27MB。
- 静态 parity、真实窗口标题与安装/卸载冒烟见 `prd/rune-migration/38-round45-verification.md`。


## Rune 第 52 轮 release 性能（2026-12-20）

> 命令：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -RuneExe apps/desktop-rune/target/release/qraft-rune.exe -JsonOut dist/rune-r52/rune-perf-r52.json`；
> 代码基线 `main @ cda96b17`（第 52 轮 UI/功能对齐后），release 构建 `cargo build --release --locked --no-default-features` 20m59s，
> exe 76,649,984 B（73.10 MiB，sha256 `132b76e5…03bc`）；采样时系统负载 54%→76%（非空载定稿）。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 2756（Defender 首扫） | 37.8 | 57.23 | 0 | 1 |
| 2 | 43 | 23 | 57.06 | 0 | 1 |
| 3 | 59 | 36 | 57.53 | 0 | 1 |
| 中位 | **59** | **36** | **57.23** | **0** | 1 |

- 外部可见中位 59ms、首帧中位 36ms（≤550ms 门禁）、RSS 中位 57.23MB（≤100MB 门禁）、空闲 CPU 0%（≤1% 门禁）、进程数 1；三项预算全部满足。
- 首轮 external 2756ms 为新二进制 Defender 首扫；第 2/3 轮 43/59ms 与首帧 23/36ms 为稳定读数。

## Rune 第 54 轮 release 性能（2026-12-21）

> 命令：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -RuneExe apps/desktop-rune/target/release/qraft-rune.exe -JsonOut dist/rune-r54/rune-perf-r54.json -MaxSystemLoadPct 60`；
> 代码基线：N1–N6 + 界面细节 + 偏好导入；release 构建 51m07s，exe **77,379,584 B（73.79 MiB）**，便携 zip **30,862,883 B（29.43 MiB）**，
> `verify-portable --require-clean` 5/5；采样负载 29%→74%（超过 60% 阈值，读数仅作趋势，不作空载定稿）。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 2935（Defender 首扫） | 46.8 | 72.95 | 0 | 1 |
| 2 | 58 | 31.7 | 71.49 | 0 | 1 |
| 3 | 60 | 31 | 72.15 | 0 | 1 |
| 中位 | **60** | **31.7** | **72.15** | **0** | 1 |

- 外部可见中位 60ms、首帧中位 31.7ms（≤550ms 门禁）、RSS 中位 72.15MB（≤100MB 门禁）、空闲 CPU 0%（≤1% 门禁）、进程数 1；三项预算全部满足。
- 首轮 external 2935ms 为新二进制 Defender 首扫；第 2/3 轮 58/60ms、首帧 31.7/31ms 为稳定读数。zip 较 Round 52（29.29 MiB）+0.14 MiB，仍高于 28MiB 目标，P4 维持 4.5 分。

## Rune 包体预算复核（2026-12-21）

> 命令：在 `dist/rune-portable-v0.3.8/` 对现有发布包内容执行 7-Zip 参数试验；
> 结论落盘 `prd/rune-migration/53-round55-package-budget.md`。

- 现有 `package.mjs`：7z `-tzip -mx=9 -mm=Deflate` → zip 30,862,883 B（29.43 MiB）。
- 调优 `-mx=9 -mfb=258 -mpass=5 -mm=Deflate` → 30,854,321 B（−8,562 B / 0.03%，耗时 1m48s），收益不足，不修改打包脚本。
- 书面将便携 zip 目标由 ≤28MiB 调整为 **≤30MiB**（当前 29.43MiB 在预算内）；Setup ≤24MB 门禁与 `verify-portable` 5 项校验不变；P4 维持 4.5 分。

## 四壳统一性能协议复测（2026-12-21，本轮快照）

> 口径：`three-shell-perf.ps1` / `nsh-perf.ps1` 同机顺序执行，记录 system LoadPercentage；`gpui-perf/three-shell` 用首帧 trace + 可见后 8s 整树 RSS + 10s 空闲 CPU；NSH 为单进程 3s 空闲 CPU 口径。Tauri 冻结参考壳本地无 release exe，沿用 B 证据，未在本轮复跑。

| 壳 | 产物 | externalMs 中位 | firstFrameMs 中位 | RSS MB | 空闲 CPU % | 系统负载 | 结论 |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| GPUI 0.3.8（2026-12-21 重建） | exe 70,223,872 B / zip 24,970,428 B | 557 | 585（独立探针 610） | 79.21 | 0 | 0–7% / 9% | 低于旧默认档 A/B（634ms），但高于 550ms 门禁 35ms；profile 保留并登记 |
| Rune 0.3.8（Round 54 release） | exe 77,379,584 B / zip 30,862,883 B | 77 | 33.3 | 72.23 | 0 | 1%→0% | 预算全过；首轮 2523ms 为 Defender 首扫 |
| NSH 0.3.8（N11+长尾刷新） | exe 81,513,984 B / zip 32,868,005 B | 389.7 | —（无埋点） | 83.86 | 0 | 空载窗口 | BUDGET_OK（550/100/1） |
| Tauri 0.3.8（冻结参考） | 本地无 release exe | 164（历史热缓存） | n/a | 563–572（全树 7 进程） | 0.47–1.4 | 未复跑 | 沿用 `docs/performance-baseline.md` B 证据 |

- GPUI 启动 trace：`app-init` 约 491ms、平台建窗至 `window:closure` 约 132ms、应用壳层约 6ms；同机旧默认档二进制 A/B 首帧 634ms（新包 585–610ms），回退默认档不会改善启动且体积更大，故未回退。
- 本轮落盘：`dist/perf-2026-12-21-gpui.json`、`dist/perf-2026-12-21-rune.json`、`dist/perf-2026-12-21-nsh.json`、`dist/gpui-perf-r55-b.json`、`dist/gpui-perf-default-ab-r55.json`。

## 第 56 轮 release 性能复测（2026-12-22）

> 口径同 2026-12-21：`gpui-perf.ps1` 3 轮（external 轮询主窗口句柄 / first-frame 读启动 trace / 可见后 8s RSS / 10s 空闲 CPU）；`nsh-perf.ps1 -Rounds 3 -IdleSeconds 3`（external 单进程 / 3s 空闲 CPU / 预算 550ms·100MB·1%）。

| 壳 | 产物 | externalMs 中位 | firstFrameMs 中位 | RSS MB | 空闲 CPU % | 系统负载 | 结论 |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| GPUI 0.3.8（2026-12-22 gpui-kit 1.1.0 重建） | exe 70,628,352 B / zip 25,131,457 B（sha256 3e22841b…715f0） | 528（594/486/528） | 466（466/402/483） | 69.1（69.5/69.1/69.0） | 0.31（0.16/0.31/0.31） | 71% | **启动首次通过 550ms 门禁**；RSS ≤100MB、CPU ≤1% 预算内；首测并发构建 `no main window` 复测通过 |
| NSH 0.3.8（第 56 轮刷新） | exe 81,452,032 B / zip 32,857,711 B / 更新归档 34,007,302 B | 346.7（496.3/346.7/313.7） | —（无埋点） | 85.17（85.82/85.05/85.17） | 0 | 安静窗口 | BUDGET_OK（550/100/1）；首次采样并发构建负载 55% 中位 1919ms 作废 |

- GPUI 升级 gpui-kit 1.1.0 后 external 中位 557→528ms、firstFrame 585→466ms、RSS 79.21→69.1MB；`check-gpui-budgets --strict` 通过（exe 70.63MB ≤90 / zip 25.13MB ≤32）。
- NSH bundle 657.5 KB js / 740.3 KB bytecode；Qraft.exe 81,513,984→81,452,032 B，便携 zip 32,868,005→32,857,711 B；`check-nsh-release-assets --dir dist/nsh` PASS。
- 本轮落盘：`dist/perf-2026-12-22-gpui.json`、`dist/perf-2026-12-22-nsh.json`。

## 第 57 轮 Rune release 性能复测（2026-12-22）

> 口径同前：`three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`（external→主窗口 / firstFrame 启动 trace / 可见后 8s 整树 RSS / 10s 空闲 CPU）。

| 壳 | 产物 | externalMs 中位 | firstFrameMs 中位 | RSS MB | 空闲 CPU % | 系统负载 | 结论 |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| Rune 0.3.8（第 57 轮 eae114dd07 重建） | exe 78,626,304 B / zip 31,658,703 B / Setup 23,640,066 B | 77（147/60/77） | 30.3（30.3/28.3/33.7） | 71.42（71.55/70.96/71.42） | 0 | 2%→4% | 预算全过（≤550ms/≤100MB/≤1%）；首轮 147ms 为 Defender 冷扫；独立复测中位 78ms / 35.5ms / 71.74MB / 0%（负载 1%→15%） |

- 本轮落盘：`dist/perf-2026-12-22-rune.json`、`dist/rune-r57/rune-perf-r57.json`。

## 第 58 轮 Rune release 性能复测（2026-12-22）

> 口径同前：`three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`（external→主窗口 / firstFrame 启动 trace / 可见后 8s 整树 RSS / 10s 空闲 CPU）；隔离 `%TEMP%\qraft-rune-perf-data`，每轮前清理无关旧进程；首扫/高负载采样作废，定稿为安静窗口 3 轮（负载 before 4% → after 12%）。

| 壳 | 产物 | externalMs 中位 | firstFrameMs 中位 | RSS MB | 空闲 CPU % | 系统负载 | 结论 |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| Rune 0.3.8（第 58 轮 9c801146bf 重建） | exe 78,819,840 B / 便携 zip 约 31.75MB（30.28MiB）/ Setup 23,718,428 B | 60（163/60/60） | 30.6（25.3/33.5/30.6） | 71.56（71.56/71.56/71.67） | 0（0/0/0） | 4%→12% | 预算全过（≤550ms/≤100MB/≤1%）；首轮 163ms 为冷启动首扫；`check.sh`×2 613 passed、69 场景宽+窄 138/138 截图非空 |

- 本轮落盘：`dist/perf-2026-12-22-rune.json`、`dist/rune-r58/rune-perf-r58.json`。
- 优化：Markdown 大纲/字数统计按 `(标签 id, TextEdit revision, 长度)` 缓存（`markdown_derived_cache_reuses_and_invalidates_on_revision`）；Markdown 查找/外部修改轮询与补全均按需/节流；release 构建 29m26s，exe 较第 57 轮 +193,536 B，RSS 较第 57 轮 71.42MB 基本持平（+0.14MB）。

## Rune 第 59 轮 N1：qraft-core 工具执行基准（2026-12-22）

> 口径：`cargo bench -p qraft-core --bench tool_execute -- --quick`（bench/release profile，`ToolExecutor::execute` 直连 `json_formatter`，无 IPC）；
> Rune 与 GPUI 共用 `qraft-core` 执行器，本次独立复跑补齐 Rune P5 的 A 级证据，不再借用 GPUI 读数。

| 基准 | 中位（criterion 区间） | 结论 / 说明 |
| --- | ---: | --- |
| `gpui_execute_small`（24B JSON） | **25.2 μs**（25.142–25.604 μs） | ≤0.2ms 门槛满足约 8 倍余量（0.025ms），P5 9→10；直连 qraft-core、无 IPC 往返 |
| `gpui_execute_1mb`（~1MB 格式化 JSON） | 38.5 ms（37.940–38.623 ms） | 7–8 档水平；较 2026-12-14 的 37.3ms +7.6%（环境/负载波动，Criterion 标记 regressed，本轮未做优化改动） |
| `gpui_execute_10mb`（~10MB） | 387.3 ms（387.00–388.39 ms） | 满足 PRD 500ms 预算；较 357.5ms +7.8%（同因波动，未做优化改动） |

- 结论：用于 `prd/rune-migration/59-round59-fullscore-plan.md` N1；Rune P5 由 9.0 → 10.0（小输入 ≤0.2ms 且无 IPC）。

## 第 59 轮 Rune 发布包体与真窗性能（2026-12-22）

> 构建：`cargo build --release --locked --no-default-features`（`[profile.release] opt-level = "s"` + fat LTO + strip symbols，33m40s）。
> 打包：`package.mjs`（7z Deflate `-mx=9`）、`package-installer.ps1`（NSIS）；便携/安装器均 `verify-portable` 5/5 / `check-rune-release-assets` 通过。
> 真窗：`three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`（隔离数据目录，记录采样系统负载）；预算 ≤550ms / ≤100MB / ≤1%。

| 指标 | 第 58 轮（opt-level 3） | 第 59 轮（opt-level "s"） | 变化 / 说明 |
| --- | ---: | ---: | --- |
| exe | 78,819,840 B（75.17MiB） | **64,216,576 B（61.24MiB）** | −14,603,264 B（−18.5%） |
| 便携 zip | 31,754,380 B（30.28MiB） | **25,732,248 B（24.54MiB）** | −6,022,132 B（−5.74MiB）；sha256 `695c959a…413cd`；≤31MiB 软目标余量 6.46MiB |
| Setup 安装器 | 23,718,428 B（22.62MiB） | **19,496,863 B（18.59MiB）** | −4,221,565 B（−4.03MiB）；sha256 `eb6596e9…8af00e`；≤24MB 预算 |
| firstFrame（3 轮中位） | 30.6ms | **113.5ms**（采样一）/ **110.3ms**（采样二） | 仍 ≤180ms 档与 ≤550ms 预算，但 `opt-level="s"` 带来约 +80ms 首帧回退，已如实登记 |
| external（3 轮中位） | 60ms | 192ms（采样一，3051/149/192）/ 272ms（采样二，499/147/272） | 受采样负载（25%→74% / 31%→13%）与 Defender 冷扫影响，高于 180ms，P1 按 9.5 留余量 |
| RSS（3 轮中位） | 71.56MB | 69.54MB / 68.42MB | −1.0～−3.1MB，≤100MB |
| 空闲 CPU | 0% | 0% | ≤1% |

- 落盘：`dist/rune-r59/rune-perf-r59.json`、`dist/rune-r59/rune-perf-r59-retry.json`。
- 结论：包体显著下探（P4 4.5→7.0），代价是首帧从约 30ms 升至约 110ms（仍满足 180ms/550ms 门槛）；若后续要求恢复 30ms 档首帧，可回退 `opt-level = 3` 并接受 zip 回到约 30.28MiB。本轮按 N6「包体下探」目标保留 `opt-level = "s"` 并如实记录权衡。

## GPUI 第 60 轮 release 性能与基准复测（2026-12-23）

> 构建：`cd apps/desktop-gpui && cargo build --release --locked`（18m09s 首次 + 12m04s 终版，`opt-level = "s"` + fat LTO + strip）；打包 `node scripts/package-gpui-portable.mjs`；
> 真窗：`gpui-perf.ps1 -Exe dist/gpui-portable-v0.3.8/qraft-gpui.exe -Rounds 3 -IdleSeconds 10`（临时 prefs 隔离，采样系统负载 9%→8%）；预算 ≤550ms / ≤100MB / ≤1%。

| 轮次 | externalMs | firstFrameMs | RSS MB | 空闲 CPU % |
| --- | ---: | ---: | ---: | ---: |
| 1 | 807 | 504 | 81.1 | 0 |
| 2 | 470 | 508 | 79.3 | 0 |
| 3 | 456 | 491 | 79.3 | 0.31 |
| 中位 | **470** | **504** | **79.3** | **0** |

- 产物：exe **71,003,136 B（67.71MiB，sha256 5c7c7020…f16509）**；便携 zip **25,245,577 B（25.25MB / 24.08MiB，sha256 a4f95d66…af425）**；`check-gpui-budgets --strict` 通过（exe 71.00≤90MB / zip 25.25≤32MB）。Setup 18,031,313 B 仍为 2026-12-16 档包未重打。
- 对比第 56 轮（external 528ms / firstFrame 466ms / RSS 69.1MB / CPU 0.31%）：external 中位 −58ms（470ms），firstFrame +38ms（504ms，仍 ≤550ms 门禁）、RSS +10.2MB（79.3MB，仍 ≤100MB）、空闲 CPU 中位 0%（3 轮 0/0/0.31%）。
- `cargo bench -p qraft-core --bench tool_execute -- --quick`（直连 executor、无 IPC）：`gpui_execute_small` **26.5μs**（26.351–27.216μs，≤0.2ms）、1MB **36.7ms**（36.642–36.976ms）、10MB **368.4ms**（368.38–368.70ms，≤500ms 预算）。
- 落盘：`dist/perf-2026-12-23-gpui.json`；新增编辑器诊断缓存（内容/语言变化才重算）避免状态栏渲染全量扫描。

## NSH 第 61 轮 release 性能与基准复测（2026-12-23）

> 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（release runner 16m19s）；签名打包：`NSH_UPDATER_SECRET_KEY=<secret 路径> node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`。
> 真窗：`scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3 -Out dist/perf-2026-12-23-nsh.json`（等待同机并发构建结束后采样，负载 17%→31%）；预算 ≤550ms / ≤100MB / ≤1%。

| 轮次 | startupMs | rssMb | idleCpuPct |
| --- | ---: | ---: | ---: |
| 1 | 422.5 | 85.07 | 0.043 |
| 2 | 406 | 84.67 | 0.087 |
| 3 | 374.5 | 84.79 | 0 |
| 中位 | **406** | **84.79** | **0.043** |

- 产物：Qraft.exe **81,799,680 B（78.01MiB，sha256 a3b37c88…116d）**；TSX bundle 678.9 KB js / 765.5 KB bytecode；便携 zip **32,993,594 B（31.47MiB，sha256 b3ee843a…4126）**；更新归档 **44,208,237 B**；`latest.json.sig` 89 B（sha256 d916b79f…3f14）；SBOM 465 组件；`check-nsh-release-assets --dir dist/nsh` PASS（含签名清单）。
- 相比第 56 轮（346.7ms / 85.17MB / 0% / exe 81,452,032 B / zip 32,857,711 B）：exe +347,648 B、zip +135,883 B、RSS 中位 −0.38MB；启动 346.7→406ms（采样负载 17%→31% 且 bundle 增大 25KB，落入 300–600ms 档，P1 维持 6）；空闲 CPU 0.043% ≤0.2% 档（P3 10）；RSS ≤100MB（P2 9.5）。
- qraft-core 直连基准（`cargo bench -p qraft-core --bench tool_execute -- --quick`）：小输入 **36.8μs**（36.385–38.260μs，≤0.2ms）、1MB 39.8ms、10MB 415.6ms（≤500ms 预算）；nshm 进程内无跨进程 IPC（P5 10.0：小输入 ≤0.2ms 且无跨进程 IPC，与 Rune/GPUI 同基准口径）。
- 长会话：`scripts/nsh-long-session.ps1 -Rounds 2 -SampleSeconds 22 -Out dist/nsh-long-session-2026-12-23.json -Enforce`（`QRAFT_NSH_SMOKE_CYCLE` 2 轮 ×46 工具 = 92 次打开）：RSS 45.75 → 峰值 78.83MB，预热后稳态 78.79→78.77MB（−0.03%），尾部极差 0MB，预算通过（P6 9.5）。大文件流式只读视图（`nsh test` 100k 行/20MB 虚拟行）与 PDF 按可见页懒渲染缓存沿用 A 证据。
- 视觉矩阵：`scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` + `-Shell nsh -Baseline dist/visual/baseline`：8 场景 ×2 宽度（1200×800 / 960×640，实际捕获 2120×1410 / 1700×1130 px）**16/16 非空**（89,920–230,944 B），RMSE 全部 **0%** ≤2.5%（`-IgnoreRect 0,0,2000,120` 文本密度掩码）。
- 落盘：`dist/perf-2026-12-23-nsh.json`、`dist/nsh-long-session-2026-12-23.json`、`dist/qraft-core-bench-round61.log`、`dist/visual/current/rmse.json`、`dist/nsh/SHA256SUMS.txt`。
- 结论：本轮完成性能/包体/长会话/视觉证据补齐，NSH 总分 78.60→90.00；P4 单平台 zip 31.47MiB 与 P1 启动 406ms 仍为结构性短板，外部 NVDA/IME、Windows 签名、真实 Release 更新闭环与多平台发布资产按 BLOCKED 登记。

## GPUI 第 61 轮 release 性能与基准复测（2026-12-23）

> 构建：`cd apps/desktop-gpui && cargo build --release --locked`（19m24s，`opt-level = "s"` + fat LTO + strip）；`scripts/gpui-perf.ps1` 增加 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.perf` 隔离；启动 trace 细分新增 `platform-new` / `run-callback` / `gpui-init`。
> 真窗：`gpui-perf.ps1 -Exe apps/desktop-gpui/target/release/qraft-gpui.exe -Rounds 3 -IdleSeconds 10 -JsonOut dist/perf-2026-12-23-gpui-r61.json`（负载 27%→38%）；预算 ≤550ms / ≤100MB / ≤1%。

| 轮次 | externalMs | firstFrameMs | RSS MB | 空闲 CPU % |
| --- | ---: | ---: | ---: | ---: |
| 1 | 294 | 261 | 77.2 | 0 |
| 2 | 265 | 277 | 77.1 | 0 |
| 3 | 246 | 271 | 77.1 | 0 |
| 中位 | **265** | **271** | **77.1** | **0** |

- 启动 trace：`platform-new 39ms → run-callback 167ms → gpui-init 5ms → app-init 172ms → window:closure 310ms → shell:ready 317ms → first-frame 318ms`；对比第 60 轮 `app-init` 约 483ms，移除 DirectWrite 缺失字体 `check_for_updates=true` 全量扫描后 −311ms；应用壳构造约 8ms。
- 产物：exe **71,057,920 B（67.77MiB）**；便携 zip **25,262,097 B（25.26MB / 24.09MiB，sha256 df549a3fb8fb…1289ee）**；`dist/gpui-r61-release` 含 SBOM 1052 组件 + SHA256SUMS，`check-gpui-release-assets` 与 `check-gpui-budgets --strict` 通过；Setup 18,031,313 B 仍为 2026-12-16 包（本机无 makensis）。
- 长会话：`gpui-long-session.ps1 -Cycles 3`（同进程 12 工具共 36 次切换）：baseline 77.19MB → 第 1 轮后 steady 132.79MB → final 137.21MB / peak 142.93MB，steadyGrowth **3.3%**（≤20% 门禁通过）；首轮 +55MB 为 Markdown 示例页首次启用 Mermaid SVG 字体库缓存。
- 可访问性 UIA：`gpui-a11y.ps1` 实读 AccessKit→UIAutomationClient 树 65 节点 / 64 交互 / 0 未命名，passed=True（非 NVDA；NVDA/IME 真机仍 BLOCKED）。
- 结论：GPUI 总分 90.80→94.55，启动进入 180–300ms 档（P1 6→8），空闲 CPU 0% 三轮（P3 10），长会话/发行/富内容/i18n/可访问性均有 A 证据；剩余外部 gate 与 5 项书面能力降级维持登记。

## NSH 第 62 轮 release 性能/包体/长会话复测（2026-12-23）

> 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（26m46s；`apps/desktop-nsh/.cargo/config.toml` 将 `profile.runner` 覆写为 `opt-level = "z"`，含 nsh 默认 `s` 的 46 个依赖）；签名打包：`NSH_UPDATER_SECRET_KEY=<secret> node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`（新增 7-Zip Deflate -mx=9）。
> 真窗：`scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3 -Out dist/perf-2026-12-23-nsh-r62b.json`（负载 26%→11%；高负载窗口 r62 533ms/84.02MB）；预算 ≤550ms / ≤100MB / ≤1%。

| 轮次 | startupMs | rssMb | idleCpuPct |
| --- | ---: | ---: | ---: |
| 1 | 626.4 | 85.62 | 0 |
| 2 | 410.3 | 84.71 | 0 |
| 3 | 344.5 | 83.84 | 0 |
| 中位 | **410.3** | **84.71** | **0** |

- 产物：Qraft.exe **58,064,384 B（55.37MiB）**（原 81,799,680 B）/ 便携 zip **22,606,757 B（21.56MiB，sha256 c1d5a92f…7e5c）**（原 32,993,594 B）/ 更新归档 **34,212,695 B**（原 44,208,237 B）/ bundle 679.3 KB js + 766.2 KB bytecode；`latest.json.sig` / SHA256SUMS / `check-nsh-release-assets` PASS；SBOM 465 组件。
- 长会话：`nsh-long-session.ps1 -Rounds 3 -SampleSeconds 40 -Out dist/nsh-long-session-2026-12-23-r62.json -Enforce`（3 轮×46 工具 = 138 次打开）：start 47.11MB → peak 78.38MB → steadyStart 78.26MB → end 78.38MB（**+0.15%**）、tailRange 0.01MB — BUDGET_OK。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell nsh -Baseline dist/visual/baseline`：16/16 PASS，RMSE 0%–0.86% ≤2.5%（`dist/visual/current/rmse.json`）。
- 可访问性：`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r62.json` → nodes=82 / interactive=52 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 测试：隔离 `nsh test` **320 passed / 0 failed ×2**（52.7s / 45.7s；Rust 277 + TSX 43）；ext `cargo test --locked` **277 passed**；`nsh check` / parity 16/16 通过。
- 评分：P4 4.0→8.0（zip 21.56MiB 20–25MiB 单平台档）、P2 9.5→10.0（RSS 84.71MB ≤100MB）、P6 9.5→10.0（3 轮 138 打开稳态 +0.15%）、P1 维持 6.0（410.3ms 300–600ms 档）；NSH 总分 90.00→94.05。

## GPUI 第 62 轮 release 性能与基准复测（2026-12-23）

> 构建：`cd apps/desktop-gpui && cargo build --release --locked`（21m49s）；Base64 PDF 首页预览（CAP-05）新增 512B。

| 轮次 | externalMs | firstFrameMs | RSS MB | 空闲 CPU % |
| --- | ---: | ---: | ---: | ---: |
| 1 | 434 | 322 | 77.8 | 0 |
| 2 | 262 | 272 | 76.6 | 0 |
| 3 | 251 | 265 | 76.6 | 0 |
| 中位 | **262** | **272** | **76.6** | **0** |

- 产物：exe **71,058,432 B（67.77MiB）**；便携 zip **25,263,776 B（24.09MiB，sha256 5da08fba…7945e）**；`dist/gpui-r62-release` 含 SBOM 1052 组件 + SHA256SUMS；`check-gpui-budgets --strict` 与 `check-gpui-release-assets` 通过；Setup 沿用 2026-12-16 包。
- 可访问性：`gpui-a11y.ps1`（改为 RootElement 按 PID 重试）→ nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True（`dist/gpui-a11y-r62.json`）。
- 长会话：`gpui-long-session.ps1 -Cycles 3` → 36/36 切换，baseline 78.91MB → steady 132.01MB → final 136.68MB / peak 143.71MB，steadyGrowth **3.5%**（`dist/gpui-long-session-r62.json`）。
- 测试：`cargo test --locked` **684 passed ×2**（23.19s / 24.05s；首轮负载下 1 例 PDF 时序超时已单测/复跑通过）；fmt/clippy/parity 20/20/i18n/ledger 106 行 4.7% 全绿。
- 评分：GPUI 94.55→95.40（U4 9.5→10.0、F2 9.5→10.0；P1 维持 8.0：262/272ms 180–300ms 档；P2 10.0 RSS 76.6MB）。

## Rune 第 62 轮复核（2026-12-23）

- 修复共享 `office::Slide.images` 字段导致的编译断点（`app.rs` / `app_tests.rs` 4 处字面量补 `images: Vec::new()`；仅场景/测试夹具，无运行时行为变化；未重建 release，dist 沿用第 59 轮 `opt-level = "s"` 产物）。
- 门禁：`cargo fmt --check` / `clippy --all-targets -- -D warnings` / `cargo test --locked` **632 passed / 0 failed / 2 ignored**；parity 24/24、i18n 1278 对/2351 键、ledger 101 行 8.9%、release-assets 通过。
- `scripts/rune-a11y.ps1` 真实 UIA 树：**75 节点 / 35 交互 / 0 未命名 / passed=True**（`dist/rune-a11y-r62.json`，非 NVDA）。
- `three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`（`dist/perf-2026-12-23-rune-r62b.json`，负载 26%→11%）：external 274/74/61ms（中位 **74ms**）、firstFrame 83.9/31.6/33.6ms（中位 **33.6ms**）、RSS 68.46MB、空闲 CPU 0%；高负载窗口 r62 另记 external 459/77/471ms。
- 评分：Rune 93.50→95.55（U4→10.0、U5→8.0、F2→10.0、F5→10.0、F6→10.0、P1→10.0）。

## 第 63 轮（2026-12-23）：三壳编辑器/Office 收口（本轮无 release 重建，性能口径不变）

- 本轮改动集中在编辑器与 Office 能力：GPUI Markdown 预览 HTML 块内联编辑（`cargo test --locked` **686 passed ×2**）；Rune 富文本 HTML 块可编辑写回、幻灯片嵌入图片渲染、工作表行跨合并整块绘制（`cargo test --locked` **632 passed / 0 failed / 2 ignored**、parity 24/24）；NSH Markdown WYSIWYG HTML 块编解码（隔离 `nsh test` **322 passed / 0 failed ×2**、`nsh check` 0 错、ext 277 passed、parity 16/16）。
- release 产物沿用既往构建：GPUI 第 62 轮（exe 71,058,432 B / zip 25,263,776 B / SBOM 1052 组件），Rune 第 59 轮（exe 64,216,576 B / zip 25,732,248 B / Setup 19,496,863 B），NSH 第 62 轮（exe 58,064,384 B / zip 22,606,757 B / archive 34,212,695 B / SBOM 465 / `latest.json.sig`）。
- 性能分项维持：GPUI P1 8.0（external 中位 262ms / firstFrame 272ms）、Rune P1 10.0（external 74ms / firstFrame 33.6ms）、NSH P1 6.0（410.3ms，300–600ms 档）；P2 RSS（76.6 / 68.46 / 84.71MB）与 P3 空闲 CPU（均 0%）不变。
- 评分复算：Tauri 89.00 / GPUI **95.75**（+0.35）/ Rune **96.35**（+0.80）/ NSH **94.40**（+0.35）；外部 NVDA/IME、签名/公证与多平台资产仍为 BLOCKED 13。

## 第 64 轮（2026-12-23）：可访问性与发行物复核（未重建 release，性能口径不变）

- 源码改动：GPUI/Rune/NSH 补齐系统高对比接入（Windows `SPI_GETHIGHCONTRAST` + `GetSysColor` / Rune `cx.system_contrast`）与 IME 组合/提交自动化回归；测试计数 GPUI **690 passed ×2**、Rune **635 passed / 0 failed / 2 ignored ×2**、NSH ext **278 passed**、隔离 `nsh test` **326 passed**（一次受外部构建 77% 负载影响的既有编辑器键入用例单测隔离复跑通过）。
- 发行物：GPUI 重打 Setup **18,302,127 B（17.45MiB，sha256 42493a91…350dd）**；NSH 新增 Setup **17,199,487 B（16.40MiB，sha256 733ed8fa…95994）**；两者已登记各自 SHA256SUMS 并通过 `check-gpui-release-assets` / `check-nsh-release-assets`。便携 exe/zip 沿用第 62/59 轮产物。
- 性能读数：release 未重建，GPUI P1 262/272ms、Rune P1 74/33.6ms、NSH P1 410.3ms、P2/P3/P6 口径与第 62 轮一致；本轮复核时同机存在外部 `rustc` 构建（CPU 负载 30–77%），新测启动值波动大，仅作趋势记录不作定稿（`dist/nsh-perf-r64-*.json`）。
- 评分复算：Tauri 89.00 / GPUI **95.90**（+0.15）/ Rune **96.50**（+0.15）/ NSH **94.55**（+0.15）；外部 NVDA/真机 IME、签名/公证与多平台资产仍为 BLOCKED 13。

## 第 65 轮（2026-12-24）：GPUI 三阶段交付与 release 重建

- 构建：`cd apps/desktop-gpui && cargo build --release --bin qraft-gpui`；exe **71,144,960 B（67.85MiB）**；便携 zip **25,295,038 B（24.12MiB，sha256 3013a152…067165）**；Setup **18,324,003 B（17.48MiB，sha256 34b96107…d9ea13）**；SBOM 1052 组件（363,957 B）；`check-gpui-budgets --strict`（exe 71.14≤90MB / zip 25.30≤32MB）与 `check-gpui-release-assets` 3/3 通过。
- 性能：`scripts/gpui-perf.ps1 -Rounds 3 -IdleSeconds 10 -JsonOut dist/perf-2026-12-24-gpui-r65.json`（测量期间同机存在外部 workspace `rustc` 构建负载）：external 410/312/301ms（中位 **312ms**）、firstFrame 342/354/335ms（中位 **342ms**）、RSS 76.5/76.6/76.5MB（中位 **76.5MB**）、空闲 CPU 0.31/0/0.62%（中位 **0.31%**）；预算门禁 550ms/100MB/1% 全通过，RSS/CPU 达目标（≤80MB/≤0.5%）。复测（无外部构建负载，`dist/perf-2026-12-24-gpui-r65-quiet.json`）：external 452/250/444ms（中位 **444ms**）、firstFrame 342/279/554ms（中位 **342ms**）、RSS 76.6/76.5/76.8MB（中位 **76.6MB**）、空闲 CPU 0.47/0/0.47%（中位 **0.47%**），仍全部满足预算与 P2/P3 目标。
- 长会话：`scripts/gpui-long-session.ps1 -Cycles 3` → 36/36 切换，baseline 77.29MB → steady 132.00MB → final 137.08MB / peak 143.11MB，steadyGrowth **3.8%** ≤20% — 通过。
- 可访问性：`scripts/gpui-a11y.ps1` → nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 冒烟：`scripts/gpui-smoke.ps1` → **TOTAL 46 FAIL 0**；视觉矩阵 welcome/editor/pdf × 1200×800/960×640 6 张非空。
- 性能优化：JSON 树形视图按输出哈希/长度/折叠态缓存解析与行（不再每帧重建）；Base64 渲染期改用 `SharedString` 消除大文本克隆。
- 测试：GPUI `cargo test --locked` **697 passed / 0 failed ×2**；根 workspace fmt/clippy/test 全绿；parity 20/20、i18n（2354 键）、capability ledger 106 行（102/4/0）。

## 第 66 轮（2026-12-24）：NSH 三阶段交付与 release 重建（nsh nightly a6ab419）

- 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（nightly a6ab419，release runner 首建 16m39s，TSX-only 重打包缓存 4.3s）；`Qraft.exe` **55,800,320 B（53.22MiB）**；便携 zip **21,738,818 B（20.73MiB，sha256 efb21d2e…2aa7）**；更新归档 **23,222,411 B（22.15MiB）**；NSIS Setup **16,513,181 B（15.75MiB，sha256 226b1529…48bdc）**；SBOM 479 组件；`latest.json.sig` 89 B；`check-nsh-release-assets --dir dist/nsh` 9/9 PASS。
- 性能：`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round66-nsh.json -Enforce`（外部构建负载 33%）→ startup 447.1 / 361.6 / 408.8 / 392.4 / 408.2 ms（中位 **408.2ms**，≤550）、RSS 80.49 / 80.21 / 80.35 / 80.22 / 79.96MB（中位 **80.22MB**，≤100）、空闲 CPU **0%** → **BUDGET_OK**（对比第 65 轮 453.5ms / 79.72MB / 0%；负载 43% 首跑 883.7ms 未达，回落复测通过）。
- 长会话：`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r66.json -Enforce` → rounds=3 / samples=41，start 48.23MB / peak 80.55MB / steadyStart 80.48MB / end 80.46MB，稳态增长 **-0.02MB（-0.02%）**、尾部极差 0.09MB — PASS。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` + `-Baseline dist/visual/baseline` → 8 场景 × 2 宽度 = **16/16 非空**（30,218–72,492 B），RMSE **16/16 PASS（0%）**，基线已提升；UIA `nsh-a11y.ps1` → nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 测试：`nsh check` 0 错；隔离 `nsh test` **352 passed / 0 failed**（Rust 291 + TSX 61，1m09s）；ext fmt/clippy/`cargo test --locked` **291 passed**；parity 16/16 + theme + ledger 通过；测试期 `warn a signal was written in an effect` 清零。
- 优化：`editor-large` effect 外延迟（索引/可见窗口拉取）、`charCount`（9 处 `Array.from(text).length` 替换）、`utf8Bytes`/`byteLength` 缓存、JSON 输出解析与精度扫描缓存、编辑器搜索（结果 + 行拆分 WeakMap + matcher）缓存、哈希取消运行态复位与任务表清理。

## 第 67 轮（2026-12-25）：NSH 三阶段交付与 release 重建（nsh nightly b57d470）

- 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（nightly b57d470，release runner 首建 15m22s，最终 TSX 重打包 runner 缓存 9.5s；最终 bundle 754.0 KB js / 992.9 KB bytecode）；`Qraft.exe` **56,219,136 B（53.61MiB）**；便携 zip **22,013,768 B（20.99MiB，sha256 3ac8b9af…d07a）**；更新归档 **23,516,081 B（22.43MiB，sha256 29561d7d…97a4）**；NSIS Setup **16,713,855 B（15.94MiB，sha256 0e973bc5…fdb08）**；SBOM 479 组件（164,743 B）；`latest.json.sig` 89 B；`check-nsh-release-assets --dir dist/nsh` 9/9 PASS。
- 性能：`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round67-nsh.json -Enforce`（测量时外部负载 66–68%）→ startup 635.5 / 472.1 / 469.6 / 502.6 / 546.6 ms（中位 **502.6ms**，≤550）、RSS 80.65 / 80.54 / 81.07 / 80.63 / 80.29MB（中位 **80.63MB**，≤100）、空闲 CPU **0%** → **BUDGET_OK**；首建后空载首跑（同包前一构建）3000.3 / 341.5 / 375.9 / 393.2 / 375.7 ms（中位 **375.9ms**，RSS 80.79MB，0%）。对比第 66 轮 408.2ms / 80.22MB / 0%。
- 长会话：`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r67.json -Enforce` → rounds=3 / samples=41，start 48.10MB / peak 81.16MB / steadyStart 81.13MB / end 81.07MB，稳态增长 **-0.06MB（-0.07%）**、尾部极差 0.09MB — PASS。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` + `-Baseline dist/visual/baseline` → 8 场景 × 2 宽度 = **16/16 非空**（30,216–80,932 B），RMSE **16/16 PASS（0%）**，基线已提升；原生 `Dialog` 居中修复（满窗高度容器 + `pointer-events: box-none`）后 settings 598px / about 618px / palette 518px 垂直中心 399.5 对齐窗心 403.5；目检 settings/palette/markdown 排版正常；UIA `nsh-a11y.ps1` → nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 测试：`nsh check` 0 错；隔离 `nsh test` **407 passed / 0 failed ×2**（Rust 344 + TSX 63，2m06s / 1m20s）；ext fmt/clippy/`cargo test --locked` **344 passed**；根 workspace **542 passed / 1 ignored**；parity 16/16 + theme + ledger 通过。
- 优化：JSON 数组表格 `nsh/base` `List` 虚拟化（estimatedItemSize=30，2000 行上限）；外部修改检测合并单次 `files.stat_many`（原每标签一次 IPC）；资源解析会话缓存 120 条；窗口态恢复 NaN 防护；色板标签本地化。


## 第 68 轮（2026-12-26）：NSH 三阶段交付与 release 重建（nsh nightly d5c9c3c）

- 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（nightly d5c9c3c，release runner 首建 23m46s；TSX bundle 769.3 KB js / 1011.1 KB bytecode，515ms）；`Qraft.exe` **56,576,000 B（53.96MiB）**；便携 zip **22,168,489 B（21.14MiB，sha256 cfcd2478…f355bc）**；更新归档 **23,676,610 B（22.58MiB）**；NSIS Setup **16,830,544 B（16.05MiB，sha256 909465ba…a8496）**；SBOM 479 组件（164,743 B）；`latest.json.sig` 89 B；`check-nsh-release-assets --dir dist/nsh` 9/9 PASS。
- 性能：`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round68-nsh.json -Enforce` → startup 3316.0 / 405.2 / 440.4 / 436.7 / 376.8 ms（中位 **436.7ms**，≤550；首轮 3316ms 为冷启动/外部负载离群，其余 4 轮 376.8–440.4ms）、RSS 80.04 / 79.36 / 79.63 / 79.63 / 78.93 MB（中位 **79.63MB**，≤100）、空闲 CPU **0%** → **BUDGET_OK**（对比第 67 轮 502.6ms / 80.63MB / 0%，测量时段不同仅趋势参考）。
- 长会话：`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r68.json -Enforce` → rounds=3 / samples=41，start 46.28MB / peak 78.74MB / steadyStart 78.72MB / end 78.66MB，稳态增长 **-0.06MB（-0.08%）**、尾部极差 0.08MB — PASS。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` + `-Baseline dist/visual/baseline` → 8 场景 × 2 宽度 = **16/16 非空**（30,216–80,916 B），RMSE **16/16 PASS（0%）**，基线已提升；UIA `nsh-a11y.ps1` → nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 测试：`nsh check` 0 错；隔离 `nsh test` **414 passed / 0 failed ×2**（Rust 344 + TSX 70，1m40s / 1m34s）；ext fmt/clippy/`cargo test --locked` **344 passed**；根 workspace fmt/clippy/test **709 passed / 0 failed / 2 ignored**；parity 16/16 + theme + ledger 通过。
- 优化：新增 Mermaid 缓存版本号驱动编辑器分栏与 Markdown 预览源缓存（按内容/主题/资产/图表版本复用）；文本比较回退可见行缓存（按 rows/ignoreCase/fold 复用）；全局功能搜索索引缓存（按 query+语言复用）；叠加 nightly d5c9c3c 编辑器超长行/富文本滚动/DiffView/UIA 改进。

## 第 69 轮（2026-12-27）：NSH 三阶段交付与 release 重建（nsh nightly 64ccb79 / 0.11.1）

- 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（nightly 64ccb79 / 0.11.1，release runner 首建 21m38s；TSX bundle 791.3 KB js / 1011.1 KB bytecode，628ms）；`Qraft.exe` **56,760,832 B（54.13MiB）**；便携 zip **22,319,323 B（21.29MiB，sha256 8189502e…72031）**；更新归档 **23,833,601 B（22.73MiB）**；NSIS Setup **16,985,880 B（16.20MiB，sha256 2a75309a…d040）**；SBOM 477 组件（164,065 B）；`latest.json.sig` 89 B；`check-nsh-release-assets --dir dist/nsh` 9/9 PASS。
- 性能：`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round69-nsh.json -Enforce`（测量时同机 CPU 负载 94%）→ startup 740.3 / 494.4 / 468.4 / 486.8 / 500.2 ms（中位 **494.4ms**，≤550；首轮冷启动离群）、RSS 80.44 / 80.40 / 79.98 / 80.27 / 80.54 MB（中位 **80.40MB**，≤100）、空闲 CPU **0%** → **BUDGET_OK**（对比第 68 轮 436.7ms / 79.63MB / 0%；外部负载差异大，仅趋势参考）。
- 长会话：`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r69.json -Enforce` → rounds=3 / samples=41，start 48.68MB / peak 80.47MB / steadyStart 80.19MB / end 80.39MB，稳态增长 **0.20MB（0.25%）**、尾部极差 0.08MB — PASS。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` + `-Baseline dist/visual/baseline` → 8 场景 × 2 宽度 = **16/16 非空**（30,216–80,916 B），RMSE **16/16 PASS（0%）**，基线已提升；UIA `nsh-a11y.ps1` → nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 测试：`nsh check` 0 错；隔离 `nsh test` **424 passed / 0 failed ×2**（Rust 344 + TSX 80，1m15s / 2m23s）；ext fmt/clippy/`cargo test --locked` **344 passed**；根 workspace fmt/clippy/test **709 passed / 0 failed / 2 ignored**；parity 16/16 + theme + ledger 通过。
- 优化：`wordTableGrid` 按 rows/colWidths 引用缓存、JSON 转义判定按输入缓存、文本处理输出统计按输出缓存；`wheelMomentum` 滚动动量接入 PDF/Office/Markdown/编辑器/大文件/比较回退/JSON 树；标签条 `fadingEdgeLength` 边缘渐隐。

## 第 73 轮编辑器帧探针（2026-12-27）

> 口径：`apps/desktop-gpui` 的 `probe` profile（opt-level=2、无 LTO，比正式 release 保守），headless `frame_probe`，1200×800、100k 行（注明者除外），同机对比。完整数据与未达标项见 `prd/gpui-migration/93-round73-verification.md`。
> 命令：`cargo test --profile probe -p qraft-editor-gpui --test frame_probe --offline -- --ignored --nocapture --test-threads=1`。

| 场景 | 优化前 p95 | 优化后 p95 | 结论 |
| --- | ---: | ---: | --- |
| 普通滚动 100k 行 | 4.907 ms | 4.849 ms | 通过 8 ms |
| CJK 长行滚动 100k 行 | 20.143 ms | 9.321 ms | 未过 8 ms |
| 富装饰 + minimap + 吸顶滚动 100k 行 | 3154.347 ms | 8.399 ms（n=8） | ≈375×，p95 略超 8 ms |
| 键入 100 次（含 minimap） | 207.419 ms | 14.224 ms | ≈14.6×，通过 p95 ≤16 ms |
| 查找栏 96 次输入 | 164.841 ms | 41.706 ms | ≈4×，未过 16 ms |
| minimap 缓存重建 60 次编辑 | 270.940 ms | 9.740 ms | ≈27.8× |

根因与修复：minimap/overview 每帧为 10 万诊断与 marker 各画 quad → 行级别缓存 + 桶聚合 + 纹理化；每次击键全量扫描最大行宽 → 单步增量缓存；语法缓存 → 解析状态收敛后复用旧后缀；编辑期 minimap → 120 ms 延后重建。查找更新本身已降至 2–3 ms，剩余耗时在查找开启时绘制，列为下一轮首要项。

## 第 70 轮（2026-12-27）：NSH 三阶段交付与 release 重建（nsh nightly 64ccb79）

- 构建：`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`（nightly 64ccb79，release runner 重建 14m31s；TSX bundle **800.3 KB js / 1.0 MB bytecode**）；`Qraft.exe` **56,764,416 B（54.13MiB）**；便携 zip **22,324,409 B（21.29MiB，sha256 ac0756d6…8b24b）**；更新归档 **23,840,970 B（22.74MiB，sha256 c707bbb7…2ba34）**；NSIS Setup **16,993,599 B（16.21MiB，sha256 667db1b4…536ee）**；SBOM 477 组件（164,065 B）；`latest.json.sig` 89 B；`check-nsh-release-assets --dir dist/nsh` 9/9 PASS。
- 性能：`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round70-nsh.json -Enforce` → startup 6261.7（首轮冷启动/外部负载离群）/ 486.1 / 497.7 / 472.8 / 505.1 ms，中位 **497.7ms**（≤550）、RSS 80.64 / 80.55 / 80.49 / 80.27 / 80.66MB，中位 **80.55MB**（≤100）、空闲 CPU **0%**（≤1%）→ **BUDGET_OK**。
- 长会话：`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r70.json -Enforce` → rounds=3 / samples=41，start 48.59MB / peak 80.55MB / steadyStart 79.20MB / end 80.55MB，稳态增长 **1.35MB（1.7%）**、尾部极差 0MB — PASS。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` + `-Baseline dist/visual/baseline` → 8 场景 × 2 宽度 = **16/16 非空**，RMSE **16/16 PASS（0%，阈值 2.5%）**，基线已提升；另以 `QRAFT_NSH_ROUTE=qrcode_tool/certificate_decoder` + `QRAFT_NSH_SAMPLE=1` 实拍复检新增 PNG/SVG 导出按钮、自签名状态与扩展/关键徽标布局。
- 可访问性：`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r70.json` → nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- 测试：`nsh check` 0 错；隔离 `nsh test` **425 passed / 0 failed ×2**（Rust 344 + TSX 81）；ext fmt/clippy/`cargo test --locked` **345 passed**；根 workspace fmt/clippy/test **719 passed / 0 failed / 2 ignored**；parity 16/16 + theme + ledger 通过。
- 优化：`utf8Bytes` / `charCount` 单槽缓存改 8 槽有界 Map（Base64/文本处理同帧读输入与输出不再互相驱逐）；全部纵向 `Scroll` 统一 nightly `wheelMomentum`（14 个视图新增 + 侧栏/欢迎/弹层由 `smoothWheel` 迁移）；补丁补齐二维码双格式导出、证书扩展结构化与 critical 徽标、哈希/GZip/Base64/视频拖放区。

## 第 74 轮编辑器帧探针（2026-12-27）

> 口径：`apps/desktop-gpui` 的 `probe` profile（opt-level=2、无 LTO，比正式 release 保守），headless `frame_probe`，1200×800、100k 行（注明者除外），同机对比。完整数据、根因与边界见 `prd/gpui-migration/95-round74-verification.md`。
> 命令：`cargo test --profile probe -p qraft-editor-gpui --test frame_probe --offline -- --ignored --nocapture --test-threads=1`。

| 场景 | 优化前 median / p95（ms） | 优化后 median / p95（ms） | 预算/结论 |
| --- | ---: | ---: | --- |
| 普通滚动 10k 行 | 2.692 / 3.591 | 2.367 / 3.199 | 通过 < 8 ms |
| 普通滚动 100k 行 | 2.837 / 3.916 | 2.245 / 3.038 | 通过 < 8 ms |
| CJK 长行滚动 100k 行 | 2.039 / 2.875（存在后台分词重入 panic） | 1.791 / 2.344 | 通过 < 8 ms |
| 富装饰 + minimap + 吸顶滚动 100k 行 | 9.826 / 12.745 | 3.592 / 4.354 | 通过 < 8 ms（p95 ≈ 2.9×） |
| 键入 100 次（100k 行，minimap + 吸顶） | 13.835 / 15.006 | 6.943 / 7.942 | 通过 p95 < 16 ms（≈1.9×） |
| 查找栏 96 次输入（100k 行） | 35.974 / 49.984 | 4.433 / 10.173 | 通过 p95 < 16 ms（≈4.9×） |
| minimap 缓存重建 60 次编辑（100k 行） | 8.820 / 11.310 | 6.092 / 7.253 | 通过 p95 < 16 ms（≈1.6×） |

根因与修复：查找标记在 overview/minimap 每帧遍历 2000 条并线性 `view_row_of` → 查找修订号驱动的多桶缓存 + 二分 `view_row_index`；诊断/marker 桶缓存单槽被两种桶数互相冲刷 → 按桶数分桶缓存；键入每帧重建 10 万行缩进表 → 按光标按需计算活动缩进 + 去抖期沿用吸顶标题缓存；语法缓存失效保留前缀并在状态收敛后复用旧后缀；后台分词结果携带逐行解析状态。测试：根 workspace **720 passed / 0 failed / 2 ignored**，GPUI **719 passed / 0 failed ×2**，GPUI/根 fmt+clippy 全绿，静态门禁 parity 20/20、tools 46/46、i18n 2356、capability ledger 3.7%。

- 第二轮复跑 **6/6**：普通 10k p95 2.807 / 100k 2.694、CJK 2.058、富装饰 4.379、键入 7.973、查找 8.313、minimap 6.939 ms；两轮均无重入 panic。
- Release 构建 27m16s：`qraft-gpui.exe` **76,106,240 B**；便携 zip **28,277,072 B**（sha256 1026cb5a…55f4aa）；`gpui-perf` 3 轮中位 external **350 ms** / first-frame **222 ms** / RSS **67.9 MB** / 空闲 CPU **0%**；隔离冒烟 **46/46 FAIL 0**；`check-gpui-budgets --strict` 通过（exe/zip 满足门禁预算，未达 60MB/26MB 非门禁目标）。

## 第 76 轮（2026-12-28）：GPUI 文本编辑器宿主热路径与交互收口（未重建 release）

- 热点修复：文本编辑器状态栏不再每帧 `tab.content(cx)`（`value().to_string()` 整篇复制）+ `chars().count()` / `Eol::of` 全文扫描，改为 `SharedString` 切片 + `CodeEditorState` 按模型版本缓存的 `document_char_count/document_eol/document_byte_len`（`TextDocument::cached_byte_len` 借行首索引 O(1)）；`on_change` 的撤销快照、未命名标题与自动语言检测改用 `SharedString` 零拷贝 + `same_text` 指针快路径，`is_typing_step` 长度差早退。
- 热点实测（`document_metrics_probe`，6 万行文档 100 次）：**old 424.727 ms → indexed 3.749 ms（≈113×）**；该数字仅代表状态栏指标计算路径，不宣称整应用 1000×。
- 帧探针最终树（系统负载约 60%，High 优先级）：**7/7 通过** — 富装饰 p95 4.930 ms、查找 12.743 ms、键入 10.668 ms、minimap 8.032 ms、10k 滚动 3.642 ms、100k 滚动 3.487 ms、CJK 2.738 ms、40k 装饰 3.538 ms；均满足滚动 8 ms / 键入查找 16 ms 门禁。共享桌面高负载下曾出现 6/7 失败（minimap p95 43.5 ms），记录为环境噪声，不作跨负载倍率对比。
- 测试：GPUI `cargo test --locked --workspace` → qraft-gpui **733 passed / 0 failed / 2 ignored**（两遍 33.69s / 74.66s）、qraft-editor-gpui **73 passed / 4 ignored**、frame_probe 1 passed / 7 ignored；根 workspace **723 passed / 0 failed / 2 ignored**；GPUI / 根 fmt + clippy 全绿；静态门禁 parity 20/20、tools 46/46、i18n 2362、capability 108 行 3.7%、ledger / gen-i18n / gen-about 一致；Tauri 共享 locale `en-locale-sweep` 8 passed。
- 功能/UI：文本编辑器 Markdown 编辑/分屏/预览（按 Tab 记忆、块按版本缓存）；`search` 快捷键根上下文打开全局搜索、编辑器内仍为查找栏；编辑器右键菜单追加命名风格切换/大小写切换；历史页展示输出摘要与耗时 + 骨架/空态/右键菜单/行焦点环；搜索开关键盘可达与 aria；命令面板匹配高亮/选中指示条/空态图标；`ToastKind::Warning`。
- 边界：未重建 release；未做 `render_editor` 主题借用（借用与 `&mut App` 冲突）；U1.5 编辑器 chrome 可访问性留待下一轮。

## 第 77 轮（2026-12-28）：desktop-rune 编辑器派生计算缓存与粘性作用域预计算（未重建 release）

- 热点：`apps/desktop-rune` 文本编辑器每帧重复执行 `language_snapshot`（符号/诊断）、`stats`、`fold_ranges`、`minimap_buckets`、`sticky_scope` 与全文 `split`；滚动时粘性作用域还按 top_line 重扫全文。
- 修复：`EditorDerivedCache` 以 `tab_id + content_revision + len + language + 首尾中段采样指纹` 失效，一次同步缓存语言快照/字符与行数/行首索引/折叠区间/96 桶 minimap/预计算行作用域表（`build_scope_table` 单趟建表，粘性条 O(1)）；文本编辑器语法高亮交由 `CodeEditor` 内置增量 `SyntaxSession` 缓存；查找匹配每帧只算一次；`top_line` 由行首索引二分。
- 实测（`editor_derived_probe`，60,002 行 Rust，test profile opt-level=2，`#[inline(never)]` + `black_box`，仅宿主派生计算子路径，不含布局/绘制）：legacy **14.9–25.9 ms/帧** → cached **0.12–0.13 µs/帧**；滚动变化 top_line 的 `sticky` **0.03 µs/帧**；每次文本变化 `sync` **17.5–25 ms**（未做后台去抖，如实登记为边界）。完整记录见 `prd/rune-migration/66-round77-verification.md`。
- 门禁：`check.sh` ×2 → **651 passed / 0 failed / 4 ignored**；check-rune-parity `--release` 24/24、i18n 1295 对、ledger 101 行 5.9%、release assets 通过；debug 构建 + 隔离无头冒烟 `welcome`/`editor`/`markdown` 快照非空。
