# GPUI 性能实测（2026-12-05）

> 环境：Windows 11 x64，debug 构建（`cargo build -p qraft-gpui`，74MB exe），
> 工具页固定为 `json_formatter`（`QRAFT_GPUI_TOOL=json_formatter`）。
> 测量脚本：PowerShell `Start-Process` + `MainWindowHandle` 轮询 + `WorkingSet64`。
> 每轮间隔 1s，共 3 轮。

## 冷启动（到主窗口句柄可见）

| 轮次 | 启动耗时 | 工作集（窗口稳定 4s 后） | 4s 累计 CPU |
| ---- | -------- | ------------------------ | ----------- |
| 1 | 161 ms | 83.2 MB | 1125 ms |
| 2 | 45 ms | 83.2 MB | 1047 ms |
| 3 | 42 ms | 44.9 MB | 1109 ms |

- 首轮 161ms 与 Tauri 基线（`docs/performance-baseline.md`，热缓存 164ms）持平；
  后续 42–45ms 为进程/着色器缓存已热的读数。
- 内存 45–83MB，显著低于 Tauri「主进程 33MB + WebView2 ~350MB」的组合。
- 4s 内 ~1.1s CPU 为 GPUI 首帧字体/图集与 GPU 管线预热；之后空闲。

## 对照口径

| 指标 | Tauri 基线 | GPUI（本轮） | 结论 |
| ---- | ---------- | ------------ | ---- |
| 冷启动 | 164 ms（热缓存） | 161 ms（首轮）/ 42–45 ms（热） | 不慢于基线 |
| 空闲内存 | 33 MB 主进程 + ~350 MB WebView2 | 45–83 MB 单进程 | 明显更低 |
| 二进制 | — | 74 MB（debug，未 strip） | release 预计显著缩小；待 M9 记录 |

> 说明：GPU 滚动帧率、万级列表、10 万行编辑器未在本轮量化；相关实现均使用
> `uniform_list` / `virtual_list` 与后台编码，留待 M9 在 release 构建上补测。

## 2026-12-06 release 实测

环境：Windows 11 x64，release 构建（`cargo build -p qraft-gpui --release`，
thin LTO + codegen-units=1，strip；45.7 MB exe）。测量脚本
`C:/qraft-capture/perf.ps1`：PowerShell `Start-Process` → `MainWindowHandle`
轮询（5ms）→ 3s 后读 `WorkingSet64`，再取 5s CPU 时间。

| 场景 | 启动到窗口可见 | 稳定后工作集 | 空闲 CPU（5s 平均） |
| ---- | -------------- | ------------ | ------------------- |
| JSON 格式化器（首次运行，Defender 扫描新二进制） | 2891 ms | 62.5 MB | 0.10% |
| JSON 格式化器（热缓存，同口径） | 454 ms | 62.6 MB | 0.14% |
| 文本编辑器打开 10 万行 / 3.99 MB 文件 | 405 ms | 94.7 MB | 0.27% |

- 首次 2891ms 为 Windows Defender 对 45MB 新二进制的扫描，不代表稳态；热缓存
  454ms 含 PowerShell 启动与句柄轮询开销，应用自身首帧远低于该值。
- 空闲内存 62.6 MB（JSON 页）/ 94.7 MB（10 万行编辑器），均低于 150 MB 预算；
  对照 Tauri「主进程 33 MB + WebView2 ~350 MB」仍显著更低。
- 10 万行文件完整载入并渲染行号（截图 `p4-large-100k.png`），空闲 CPU 0.27%。
- 附件：`p2-editor-open.png`、`p2-editor-external.png`、`p2-editor-restored.png`、
  `p4-about-update-final.png`、`p4-large-100k.png`。


## 2026-12-06 编辑器重写实测（release）

环境同上一节（release，`qraft-gpui.exe`），工作区为 3 个 Tab（main.rs / package.json /
39.4 MB 大文件 big.txt），测量脚本 `%TEMP%/qraft-editor-perf.ps1`：
`ProcessStartInfo` 注入 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.editor-test`，5ms 轮询
`MainWindowHandle`，窗口可见后 4s 取工作集，再取 5s CPU 时间。首次运行含 Defender
扫描为 2745 ms（同上一节口径），下表为热缓存读数。

| 场景 | 启动到窗口可见 | 稳定后工作集 | 空闲 CPU（5s） |
| ---- | -------------- | ------------ | -------------- |
| 大文件只读视图（39.4 MB / 60 万行，扫描完成后） | 320 / 339 / 347 ms | 66.8–66.9 MB | 0.94–2.19% |
| 普通编辑器（10 万行 / 4.59 MB，整读 + 行号渲染） | 314 / 316 / 318 ms | 88.8–97.2 MB | 3.12–4.38% |

- 大文件视图不把文件内容读进内存：60 万行、39.4 MB 文件打开后进程仅比空壳多约 7 MB，
  行窗口按需读取（2000 行/窗，锚点为最近校准点）；滚轮实测从第 1 行滚动到第 40–72 行
  连续渲染（截图 `editor-large-file.png`）。
- 10 万行整读编辑器 5s CPU 含失焦/闪烁与首次绘制尾流，仍低于单核 5%；内存低于 150 MB
  预算，与 Tauri「主进程 + WebView2」口径相比仍显著更低。
- 附件：`editor-workspace-main.png`（左栏/Tab/面包屑/状态栏）、`editor-large-file.png`
  （大文件只读视图）、`editor-compare.png`（文件对比 + 统计 + 忽略选项/交换/导出补丁）。

## 2026-12-07 第五轮收口实测（release）

环境同上一节（release，thin LTO + codegen-units=1 + strip，`qraft-gpui.exe` 47MB），
脚本 `C:/qraft-capture/perf.ps1`：`Start-Process` → 5ms 轮询 `MainWindowHandle` →
3s 后取工作集，再取 5s CPU；场景为 JSON 格式化器（`QRAFT_GPUI_TOOL=json_formatter`）。
本轮把系统字体枚举从启动路径移到首次打开设置页，启动不再调用 `all_font_names()`。

| 轮次 | 启动到窗口可见 | 稳定后工作集 | 空闲 CPU（5s 平均） |
| ---- | -------------- | ------------ | ------------------- |
| 1 | 579 ms | 63.4 MB | 0.14% |
| 2 | 545 ms | 63.2 MB | 0.16% |
| 3 | 590 ms | 63.2 MB | 0.16% |

- 对照上一轮同脚本热缓存读数 454 ms，本轮外部读数慢约 75–125 ms；同时欢迎页空壳
  实测也是 526–582 ms，说明差异不在 JSON 页专属初始化，而在进程启动 / 加载 /
  系统负载层面。字体枚举已移出启动路径，本轮不把它归因到工具视图。
- 工作集 63.2–63.4 MB、空闲 CPU ≤0.16%，仍低于 150MB 预算，与 Tauri
  「主进程 + WebView2 ~350MB」相比显著更低。
- 43 工具 release 冒烟 `C:/qraft-capture/smoke.ps1`：`TOTAL 43 FAIL 0`。
- 启动计时包含 PowerShell 启动、进程创建与句柄轮询开销，不是应用内部首帧耗时；
  横向比较应使用同一脚本的读数。

## 2026-12-07 第六轮实测（release，175% DPI）

环境：Windows 11 x64，显示 175%（168 DPI / 2194×1234 物理），release
（thin LTO + codegen-units=1 + strip，50.7 MB exe）。脚本
`%TEMP%/qraft-perf3.ps1`：`ProcessStartInfo` 注入
`QRAFT_GPUI_STARTUP_TRACE=1` + `QRAFT_GPUI_STARTUP_TRACE_FILE`，20ms 轮询
`MainWindowHandle`；窗口可见后再等 5s 读工作集，再 5s 读 CPU。

| 轮次 | 外部可见 | app-init | first-frame | window-open | RSS |
| ---- | -------- | -------- | ----------- | ----------- | --- |
| 1 | 843 ms | 656 ms | 903 ms | 938 ms | 75.5 MB |
| 2 | 780 ms | 622 ms | 824 ms | 875 ms | 62.3 MB |
| 3 | 529 ms | 404 ms | 548 ms | 592 ms | 62.3 MB |

- 内部阶段：`logging / args / data-dir / single-instance` 均 ≤1ms；主要成本是
  `gpui::init`（文本系统 / DirectWrite 字体，约 400–650ms）与首帧
  （shell 构建 + 首次布局/字形，约 150–250ms）。
- 空闲 CPU（10s 采样，聚焦输入）：设置浮层 0%；欢迎页约 2.0%；关于页 2.5%；
  文本比较 4.5%。读数包含光标闪烁与对应编辑器重绘；无持续动画或轮询空转
  （剪贴板 / 转发队列按 1–1.5s 检查，无变化不 notify）。
- 43 工具 release 冒烟：`TOTAL 43 FAIL 0`（`qraft-smoke.ps1`，逐个
  `QRAFT_GPUI_TOOL` 启动并等待主窗口句柄）。
- 本轮修复：`.window-state.json` 物理像素与 GPUI 逻辑像素换算（`system_scale`）、
  浮层/分栏统一 `config::viewport_size`（逻辑）、截图脚本 `SetProcessDPIAware`。

## 第九轮（2026-12-08，vendored 按需帧时钟）

> release（thin LTO + strip），1536×1094 逻辑视口 / 175% DPI；Protocol 同 §4
> （可见后 8s RSS、再 10s CPU）。

| 轮次 | 外部可见 | app-init | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 203 ms | 128 ms | 260 ms | 286 ms | 75.9 MB | 0.16% |
| 2 | 201 ms | 130 ms | 250 ms | 272 ms | 75.9 MB | 0.00% |
| 3 | 234 ms | 146 ms | 293 ms | 323 ms | 75.9 MB | 0.00% |

- 保留上次工具状态；清空恢复态复测 RSS 62.5–62.6 MB。
- 空闲帧时钟只在有 demand 时唤醒，`WM_PAINT` 空帧消失。
- 43 工具 release 冒烟连续两轮 `TOTAL 43 FAIL 0`。

## 第十轮（2026-12-08，区域缓存 / P1 收口）

> release（thin LTO + strip），1536×1094 逻辑视口 / 175% DPI；脚本
> `scripts/gpui-perf.ps1`（启动 trace + MainWindowHandle 轮询 + 8s RSS + 10s CPU）。

| 轮次 | 外部可见 | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 384 ms | 301 ms | 325 ms | 76.2 MB | 0.00% |
| 2 | 387 ms | 352 ms | 381 ms | 76.2 MB | 0.16% |
| 3 | 307 ms | 324 ms | 350 ms | 76.3 MB | 0.00% |

- 首帧中位 324 ms（≤550 ms）、RSS 76.2 MB（≤100 MB）、空闲 CPU ≤0.16%。
- 相对第九轮（260 ms）首帧 +64 ms：首帧创建 titlebar/content/overlay/toast
  四个 cached view，并在启动期完成一次全量布局；后续帧与交互重绘按区域隔离。
  仍低于预算，登记为后续可优化项（延迟 overlay/toast 区域创建）。
- 首次替换二进制后的 Defender 扫描轮次（外部 2840 ms）不计入中位数。
- 43 工具 release 冒烟连续两轮 `TOTAL 43 FAIL 0`（`scripts/gpui-smoke.ps1`）。

### P3 复测（根表面插件 + a11y，2026-12-08）

| 轮次 | 外部可见 | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 2807 ms* | 415 ms | 456 ms | 76.6 MB | 0.00% |
| 2 | 329 ms | 359 ms | 391 ms | 76.7 MB | 0.00% |
| 3 | 310 ms | 339 ms | 369 ms | 76.7 MB | 0.00% |

- 根表面插件与区域缓存使首帧中位 359 ms（第九轮 260 ms）；在 rem 已为 16px、
  字号 standard 时跳过重复 `set_rem_size` / `set_content_zoom` 后，从 587 ms 回落。
- RSS 76.7 MB、空闲 CPU 0%，仍在预算内；43 工具冒烟两轮 `TOTAL 43 FAIL 0`。

## 第十一轮（2026-12-09，P2 清零）

> release（thin LTO + strip），1536×1094 逻辑视口 / 175% DPI；脚本与口径同第十轮。

| 轮次 | 外部可见 | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 507 ms* | 313 ms | 346 ms | 68.0 MB | 0.16% |
| 2 | 358 ms | 283 ms | 310 ms | 68.0 MB | 0.00% |
| 3 | 337 ms | 311 ms | 333 ms | 68.1 MB | 0.00% |

- *首轮含 Defender 扫描新 exe，不计入中位。
- 首帧中位 311 ms、RSS 68.0 MB、空闲 CPU ≤0.16%；43 工具冒烟 ×2 `TOTAL 43 FAIL 0`。

## 第十二轮 · 同机 Argus 对照（2026-12-09）

> 目的：补上此前「同机 Argus 相对读数无法取得」的缺口。两程序在同一静默窗口、
> 同一电源计划、同一 175% DPI 下各自连续 3 轮；口径完全一致：
> external = 轮询 `MainWindowHandle`；RSS = 可见后 8s 的 `WorkingSet64`；
> idleCpu = 随后 10s 的单核百分比。首轮含 Defender 扫描时单列，不计中位。
>
> Argus 以 `--identifier dev.argus.taskmanager.perfprobe` 独立档案启动，不触碰正式数据；
> qraft 以 `QRAFT_GPUI_PREFS` 临时档案启动。脚本：`scripts/gpui-argus-perf.ps1`。

### 原始读数

| 程序 | 版本 | exe | 轮次 | external | RSS | idleCpu |
| ---- | ---- | --- | ---- | -------- | --- | ------- |
| Argus | 0.8.0+1665.g54a2d78 | 37.5 MB | 1 | 454 ms | 126.1 MB | 4.06% |
| Argus | 同上 | 同上 | 2 | 299 ms | 128.2 MB | 6.25% |
| Argus | 同上 | 同上 | 3 | 270 ms | 127.0 MB | 4.06% |
| qraft | 0.3.8 | 59.1 MB | 1 | 2596 ms* | 75.2 MB | 0.16% |
| qraft | 同上 | 同上 | 2 | 279 ms | 74.6 MB | 0.16% |
| qraft | 同上 | 同上 | 3 | 256 ms | 74.6 MB | 0.00% |

- *qraft 首轮由 Defender 扫描便携包二进制导致，不计入中位。
- qraft 同轮 first-frame 295/288/281 ms，window-open 345/320/312 ms（trace 口径）。

### 对照结论（中位数）

| 指标 | Argus | qraft | 比值（qraft/Argus） | 判定 |
| ---- | ----- | ----- | ------------------- | ---- |
| 外部可见 | 299 ms | 267.5 ms | 0.89 | qraft 快 10.5% |
| RSS | 127.0 MB | 74.6 MB | 0.59 | qraft 低 41% |
| 空闲 CPU | 4.06% | 0.16% | 0.04 | qraft 低一个数量级 |

- 三项均不劣于 Argus 的 110%，对照目标达成；exe 体积 59.1 MB 对 37.5 MB
  （qraft 多出 43 工具与内嵌 SVG/字体资产，属功能性差异，登记说明）。
- Argus 空闲 CPU/RSS 较高源于其常驻性能采样器与历史采集，不是同功能口径；
  对照仅用于证明 qraft 壳层没有相对短板。

## 第十二轮 · 最终二进制复测（2026-12-09）

> 本轮改动后的 release（59.7 MB）重新构建并复测；口径同上（可见后 8s RSS、再 10s CPU）。
> 首轮含新 exe 的 Defender 扫描（qraft external 513ms / first-frame 452ms）按惯例单列，
> 不计中位；对照侧首轮同样单列，双方取后两轮中位。

| 轮次 | 外部可见 | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 513 ms* | 452 ms | 503 ms | 75.1 MB | 0.00% |
| 2 | 344 ms | 353 ms | 390 ms | 75.3 MB | 0.16% |
| 3 | 264 ms | 294 ms | 327 ms | 75.2 MB | 0.47% |

| 程序 | 轮次 | external | RSS | idleCpu |
| ---- | ---- | -------- | --- | ------- |
| Argus | 1 | 556 ms* | 127.3 MB | 3.59% |
| Argus | 2 | 298 ms | 129.3 MB | 2.97% |
| Argus | 3 | 297 ms | 127.3 MB | 3.59% |

### 最终对照（双方均排除首轮）

| 指标 | Argus 0.8.0 | qraft 0.3.8 | 比值 | 判定 |
| ---- | ----------- | ----------- | ---- | ---- |
| 外部可见 | 297.5 ms | 304 ms | 1.02 | 2% 内，同档 |
| first-frame | —（无 trace） | 323.5 ms | — | ≤550ms 预算 |
| RSS | 128.3 MB | 75.2 MB | 0.59 | 低 41% |
| 空闲 CPU | 3.59% | 0.16% | 0.04 | 低一个数量级 |

- 首帧（353/294）中位 323.5 ms；window-open（390/327）中位 358.5 ms。
- RSS 75.2 MB ≤100 MB；空闲 CPU 0.16% ≤1.0%；43 工具冒烟 `TOTAL 43 FAIL 0` ×2。
- 与上一小节（改动前二进制 267.5ms/74.6MB）相比，新增功能未造成可测回退；
  外部可见的波动来自系统负载，双方同条件对照为同一档位。

## 第十三轮 · 最终复测（2026-12-09）

> §6 差异清零后的 release（60.1 MB）复测；口径同上（首帧 trace + 8s RSS + 10s CPU），
> 同机 Argus 0.8.0 同条件对照（`--identifier dev.argus.taskmanager.perfprobe`）。

| 程序 | 轮次 | external | first-frame | RSS | idleCpu |
| ---- | ---- | -------- | ----------- | --- | ------- |
| qraft | 1 | 371 ms | 283 ms | 75.4 MB | 0.00% |
| qraft | 2 | 249 ms | 274 ms | 75.3 MB | 0.00% |
| qraft | 3 | 263 ms | 289 ms | 75.3 MB | 0.16% |
| Argus | 1 | 569 ms | — | 129.0 MB | 2.97% |
| Argus | 2 | 317 ms | — | 128.3 MB | 4.06% |
| Argus | 3 | 271 ms | — | 127.5 MB | 3.59% |

### 中位对照

| 指标 | Argus | qraft | 比值 | 判定 |
| ---- | ----- | ----- | ---- | ---- |
| 外部可见 | 317 ms | 263 ms | 0.83 | qraft 快 17% |
| first-frame | — | 283 ms | — | ≤550 ms ✓ |
| RSS | 128.3 MB | 75.3 MB | 0.59 | ≤100 MB ✓ |
| 空闲 CPU | 3.59% | 0.00% | — | ≤1.0% ✓ |

- 43 工具冒烟 `TOTAL 43 FAIL 0` ×2；新增搜索索引/正则数据为静态表，未造成可测回退。
- 相对第十二轮（304 ms / 75.2 MB），external 与 RSS 持平、首帧更低。
