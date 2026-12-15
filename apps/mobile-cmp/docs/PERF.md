# 性能采样（Qraft Mobile）

## 口径

- 设备：Android 模拟器 / 真机需在结果中注明型号、系统版本、构建类型。
- 冷启动：`adb shell am force-stop cn.wait.qraft.mobile` 后 `am start -W`，取 `TotalTime`。
- 内存：启动并停留首页 30s 后 `adb shell dumpsys meminfo cn.wait.qraft.mobile`，取 `TOTAL PSS`。
- 安装包：`release/v<version>/Qraft-<version>-universal.apk` 字节数。
- 工具切换：首页 → Base64 → 返回 → JSON，连续 5 次取中位数（可用 `am start -W` 近似或屏幕录制人工观察）。

## 基线（2026-12-15，版本 1.0.0）

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime | 1251 / 1612 / 1757 ms，中位数 1612 ms | Pixel_10_Pro_XL 模拟器，540×1170 / 240dpi，release |
| 冷启动（全分辨率） | 5393 / 7173 / 8043 ms | 1200×2608 软件渲染，GPU 帧耗时 4950ms，环境瓶颈 |
| 首页 PSS | 35.7 MB | 启动后 30s 空闲，release |
| Release APK | 3.1 MB | R8 + 资源压缩，签名 |
| Release AAB | 5.7 MB | 上架包 |
| Debug APK | 约 25.9 MB | 未压缩，仅开发用 |
| 引擎单测 | 25 项通过 | `testDebugUnitTest` |

## 复跑命令

```bash
adb shell am force-stop cn.wait.qraft.mobile
adb shell am start -W -n cn.wait.qraft.mobile/.MainActivity
adb shell dumpsys meminfo cn.wait.qraft.mobile | grep -E "TOTAL PSS|Java Heap|Native Heap"
ls -l apps/mobile-cmp/release/v1.0.0/
```

## 与 Flutter 的对照

仓库内不存在 Flutter 工程，无法做同仓库 A/B。对照口径采用公开的 Flutter 空壳/同类工具箱基线：
冷启动 < 1.5s、PSS < 150MB、Release APK < 30MB。实测中位数 1.6s（软件渲染模拟器）已接近阈值，PSS 35.7MB 与 APK 3.1MB 显著优于阈值。Qraft 使用原生 Compose 渲染与
R8 压缩，不携带 Flutter 引擎运行时；首版目标是不劣于上述阈值，后续发版按本表复跑。
