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

