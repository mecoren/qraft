# Tauri WebView2 内存策略（P3-5）

> 结论：**不消除** WebView2 的进程树开销，也不再用「主进程 33MB」代表用户实际占用。
> Tauri 继续作为默认发布壳；GPUI / Rune 作为「性能版」可选下载，文档与更新清单如实标注两种口径。

## 1. 事实口径

| 口径 | Tauri | GPUI | Rune | 说明 |
| --- | ---: | ---: | ---: | --- |
| 主进程 WorkingSet | 33.2 MB | 64.4 MB | 83.1–84.3 MB | `perf-baseline.ps1` / `gpui-perf.ps1` 旧口径 |
| 全进程树 WorkingSet | 约 383 MB | 约 64 MB | 约 84 MB | 主进程 + 后代；Tauri 主要来自 `msedgewebview2` |
| 空闲 CPU（单核） | 0.5–1.4% | 0% | 0% | 同机同空闲窗口 |
| 冷启动（进程→窗口） | 164 ms（热缓存） | 298 ms 外部可见 | 331–379 ms 首视图 | 协议不同，P0-2 统一复测 |

新脚本 `scripts/three-shell-perf.ps1` 以**全进程树**为准，3 轮中位数写回
`docs/performance-baseline.md`；旧表保留主进程口径仅作历史对照。

## 2. 决策

1. **Tauri 仍是默认发布壳**：13.80 MB Setup / 15.80 MB zip、6 平台、更新器/签名链最完整；
   不能为了 33MB 主进程数字牺牲这些能力。
2. **不强行回收 WebView2 子进程**：渲染/GPU/Utility 进程由 Chromium 生命周期管理，
   外部 kill 会导致白屏、崩溃或更新失败；没有受支持的 API 能把它压到 GPUI 量级。
3. **GPUI / Rune 定位为性能版**：单进程 64 / 84 MB、0% 空闲 CPU，适合长会话与大文件；
   但 Office 版式、Markdown WYSIWYG、NVDA/IME、macOS/Linux 实机仍未对齐，不能作为默认。
4. **所有对外文案与性能表必须写全树口径**；主进程数字只能作为「壳自身开销」参考。
5. **重新评估触发条件**：GPUI 完成 P0-3 外部验证 + P1/P2 文档保真缺口，或用户明确以内存为首要指标时，
   再讨论切换默认壳；当前不切换。

## 3. 复测

```powershell
# 三壳各 3 轮；输出全树 RSS / 空闲 CPU / 外部可见 / 首帧
powershell -File scripts/three-shell-perf.ps1 -Shell all -Rounds 3 -IdleSeconds 10
```

结果写入 `dist/three-shell-perf.json`，按 `docs/performance-baseline.md` 的三壳表回填。
