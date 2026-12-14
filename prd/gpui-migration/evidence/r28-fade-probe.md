# 第二十八轮窗口淡入实测（2026-12-15）

命令：`powershell -NoProfile -ExecutionPolicy Bypass -File %TEMP%/qraft-r28-fixtures/probe-fade.ps1`

方法：启动 release 二进制，主窗口句柄出现后每 12ms 读取 `GWL_EXSTYLE` 与
`GetLayeredWindowAttributes`，记录 `WS_EX_LAYERED` 与 alpha；300ms 后再读一次终态。

```text
  24ms layered=False alpha=0 got=True
  44ms layered=True alpha=65 got=True
  58ms layered=True alpha=117 got=True
  74ms layered=True alpha=159 got=True
  89ms layered=True alpha=191 got=True
 106ms layered=True alpha=216 got=True
 120ms layered=True alpha=216 got=True
 135ms layered=True alpha=233 got=True
 482ms layered=False alpha=0 got=False
 497ms layered=False alpha=0 got=False
after: layered=False alpha=0 got=False
```

结论：窗口显示后立即进入 layered 淡入（~44ms alpha 65 → ~135ms alpha 233），
180ms 结束后临时 `WS_EX_LAYERED` 被移除（482ms 后 `layered=False`），不残留
样式。`PrintWindow` 不反映 layered alpha，故以 API 采样而非截图作为证据。

## A/B 与回退决定

同一源码用 `QRAFT_GPUI_SHOW_FADE` 诊断开关做两次 release 性能测试：

| 配置 | 中位首帧 | 中位外部可见 |
| ---- | -------- | ------------ |
| 无淡入 | **462 ms** | 501 ms（第 2 轮；第 1 轮 3301ms 为冷启动扫描） |
| 有淡入 | **1805 ms** | 1871 ms |

layered 路径让首帧中位增加 **1.34s**，超出 550ms 预算，故移除窗口淡入
（`platform::begin_show_fade` 与调用/开关/测试一并删除），保留其余 Argus
工艺；滚动条、按压态、菜单图标、Tooltip 不受影响。
