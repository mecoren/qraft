# GPUI 体积档验收（壳 s / 依赖 2 / fat LTO）

> 2026-12-16 · 对应 P2-3 target（zip ≤26MB / Setup ≤20MB，首帧 ≤550ms 不回归）。

## 配置

`apps/desktop-gpui/Cargo.toml`：

```toml
[profile.release]
panic = "unwind"
opt-level = "s"        # 壳自身代码按体积优化（壳段约 7–8ms）
lto = "fat"
codegen-units = 1
strip = "symbols"

[profile.release.package."*"]
opt-level = 2          # gpui/GPU/字体等依赖热路径保持 opt-level=2
```

## 体积读数（同一 release 源码 + 7-Zip Deflate `-mx=9` + NSIS dict 64）

| 配置 | exe | 便携 zip | NSIS Setup | 判定 |
| --- | ---: | ---: | ---: | --- |
| 默认 `opt-level=3` + thin LTO + 7z/NSIS 调优 | 84.01MB | 28.35MB | 20.11MB | 预算过；target 未达（旧值 29.44/21.06 已改善） |
| 全依赖 `opt-level=2` + fat LTO | 77.76MB | 26.80MB | 19.11MB | Setup target 达成；zip 差 0.80MB |
| **壳 `opt-level="s"` + 依赖 2 + fat LTO** | **70.01MB**（70,007,808 B） | **24.88MB**（24,879,053 B） | **18.03MB**（18,031,313 B） | **zip/Setup target 达成**；exe 预算 ≤90MB（target ≤60MB 未达） |

```text
node scripts/check-gpui-budgets.mjs --exe ... --zip ... --installer ...
✓ exe: 70.01MB（预算 90MB）
✓ zip: 24.88MB（预算 32MB）
✓ installer: 18.03MB（预算 24MB）
GPUI 预算门禁：通过
node scripts/check-gpui-installer.mjs → 安装器契约 OK
```

构建耗时 39m22s（同机其它项目并发构建，含 4.9GB 内存的 fat LTO 链接）。

## 启动 A/B（同机同一时段，背景 Load 17–45%）

| 二进制 | 首帧（3 轮） | 中位 | RSS | 空闲 CPU |
| --- | --- | ---: | ---: | --- |
| 默认（旧 `dist/gpui-default-backup.exe`） | 755 / 715 / 600ms | 715ms | 76.6–76.8MB | 0–0.31% |
| 本配置（壳 s） | 707 / 676 / 661ms | **676ms** | 75.7–75.8MB | 0–0.31% |

- 同条件下本配置首帧略快于默认（676 vs 715ms），未见体积换启动的回归；
  RSS 75.7–75.8MB（预算 ≤100MB）、空闲 CPU 0–0.31%（预算 ≤1%）。
- 因共用构建机背景负载，绝对首帧未在空载窗口验证 ≤550ms（与 P0-1 同一环境阻塞）；
  不据此修改 550ms 预算门禁。
