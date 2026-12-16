# Tauri WebView2 内存策略（P3-5）

> 结论：**不消除** WebView2 的进程树开销，也不再用「主进程 33MB」代表用户实际占用。
> Tauri 继续作为默认发布壳；GPUI / Rune 作为「性能版」可选下载，文档与更新清单如实标注两种口径。

## 1. 事实口径

| 口径                |               Tauri |                 GPUI |                  Rune | 说明                                                          |
| ------------------- | ------------------: | -------------------: | --------------------: | ------------------------------------------------------------- |
| 主进程 WorkingSet   |             33.2 MB |              64.4 MB |           83.1–84.3 MB | 旧口径，仅作「壳自身开销」参考                                |
| 全进程树 WorkingSet |        约 555.4 MB |              68.3 MB |               130.9 MB | P0-2 首轮有效采样；Tauri 7 进程（WebView2 浏览器/GPU/Utility） |
| 空闲 CPU（单核）    |               2.19% |                   0% |                    0% | P0-2 10s 空闲窗口，整树口径                                   |
| 冷启动（进程→窗口） | 142 ms（热缓存中位） | 373 ms（外部可见中位） | 225 ms（外部可见中位） | Rune 首帧因 0.3.8 埋点缺陷 n/a，空载复测                     |

> P0-2 采样时同机有并发编译（空闲物理内存 7.7MB），表中为自建负载开始前的有效轮次；
> 定稿读数以 `docs/performance-baseline.md` 的空载复跑为准。旧表 383MB/64MB/84MB 为
> 单进程或按启动时间归因的参考值，不能与本次全树口径直接混用。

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

# Tauri 长会话：CDP 驱动 12 工具 × 3 轮，采样全进程树 RSS 与 keepalive 挂载数
node scripts/tauri-long-session.mjs --cycles 3 --out dist/tauri-long-session.json
```

结果写入 `dist/three-shell-perf.json` / `dist/tauri-long-session.json`，按 `docs/performance-baseline.md`
的三壳表与「Tauri 长会话 RSS 实测」回填。

长会话实测（2026-12-16）：启动空闲 564.39MB → 3 轮 36 次工具切换后 766.82MB（峰值 824.18MB），
keepalive 挂载工具 DOM 恒为 5 个、进程数恒为 7；未随切换次数线性增长，但全树仍显著高于 GPUI/Rune 单进程。
