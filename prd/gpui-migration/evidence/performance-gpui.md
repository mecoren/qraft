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
