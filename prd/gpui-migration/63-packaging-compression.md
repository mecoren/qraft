# GPUI 包体压缩复验（2026-12-16）

> 对应三壳评估计划 P2-3 / 交付状态 P3-2。基线 release 二进制：
> `apps/desktop-gpui/target/release/qraft-gpui.exe`（84,008,448 B，第 32 轮最终包）。
> 后续体积档（壳 `opt-level="s"` + 依赖 2 + fat LTO）已达成 zip ≤26MB / Setup ≤20MB target，
> 见 [`65-size-profile.md`](./65-size-profile.md)。

## 变更

- `scripts/package-gpui-portable.mjs`：Windows 便携 zip 优先调用 7-Zip
  `a -tzip -mx=9 -mm=Deflate`，失败回退 Compress-Archive / tar（与 Rune 打包同口径）。
- `scripts/gpui-installer.nsi`：增加 `SetCompressorDictSize 64`（与 Rune 安装器同口径）。

## 读数

| 资产 | 改动前 | 改动后 | 预算 | 目标 |
| --- | ---: | ---: | ---: | ---: |
| 便携 zip | 29.44MB | **28.35MB**（28,345,679 B） | ≤32MB | ≤26MB（未达，差 2.35MB） |
| NSIS Setup | 21.06MB | **20.11MB**（20,112,082 B） | ≤24MB | ≤20MB（未达，差 0.11MB） |
| exe | 84.01MB | 84.01MB | ≤90MB | ≤60MB（权衡实验已登记，不以启动换体积） |

## 门禁

```text
node scripts/check-gpui-installer.mjs → 安装器契约 OK
node scripts/check-gpui-budgets.mjs --exe ... --zip ... --installer ... → 通过（exe/zip/installer）
```

未采用 `opt-level=s`（51.46MB exe 但首帧 656ms，超 550ms 预算）或 LZMA-in-zip（兼容性风险）；
剩余 target 缺口需依赖依赖裁剪/二进制减小，不改变当前 release 行为。
