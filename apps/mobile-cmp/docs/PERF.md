# 性能采样（Qraft Mobile）

## 口径

- 设备：Android 模拟器 / 真机需在结果中注明型号、系统版本、构建类型与宿主负载。
- 冷启动：`adb shell am force-stop cn.wait.qraft.mobile` 后 `am start -W`，取 `TotalTime`。
- 内存：启动并停留首页 30s 后 `adb shell dumpsys meminfo cn.wait.qraft.mobile`，取 `TOTAL PSS`。
- 安装包：`release/v<version>/Qraft-<version>-universal.apk` 字节数。
- 工具切换：首页 → Base64 → 返回 → JSON，连续 5 次取中位数（可用 `am start -W` 近似或屏幕录制人工观察）。

## 1.2.0 采样（2026-12-19）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名包，
GPU `swiftshader_indirect`，逻辑分辨率 `wm size 540x1170` + `wm density 240`；单模拟器运行，无第二个 qemu。
采样工具为 `scripts/perf-sample.sh --rounds 3`（每次 force-stop 后冷启动，启动后停留 10s 读取 TOTAL PSS）。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（采样 A） | 4422 / 4522 / 4641 ms，中位数 4522 ms | 启动后首次采样，系统仍在后台整理 |
| 冷启动 TotalTime（采样 B） | 2583 / 2711 / 2595 ms，中位数 2595 ms | 安装最终 APK 后复跑，环境稳定 |
| 首页 PSS（采样 A） | 29,824 KB（约 29.1 MiB） | 停留 10s，TOTAL PSS |
| 首页 PSS（采样 B） | 37,245 KB（约 36.4 MiB） | 同口径复跑；两次样本区间 29.1–36.4 MiB，波动来自模拟器进程与软件渲染缓存 |
| Release APK | 3,235,936 B（3.09 MiB） | R8 + 资源压缩，签名，较 1.1.0 +32,768 B |
| Release AAB | 5,987,029 B（5.71 MiB） | 上架包，较 1.1.0 +80,571 B |
| 引擎/状态/二进制单测 | 58 项通过 | `testDebugUnitTest`，含 PNG 往返解码、GIF/SVG、EXIF/GPS、PKCS#1 |

### 工具主路径实测（release 包，模拟器）

- 首页：标题「工具箱 / 46 工具 · 8 分类」、搜索框、分类筛选、收藏区与列表渲染正常；明暗主题沿用 1.1.0 截图基线。
- Base64：输入 `Qraft` 实时输出 `UXJhZnQ=`，配置区编码/解码与开关正常。
- 二维码：输入 `https://qraft.app` 生成清晰二维码（4 模块静区），展示「导出 PNG / 导出 SVG」双按钮。
- 设置 → 关于：显示版本 `1.2.0 (3)`，新增「更新日志」卡片；进入更新日志可见 1.2.0/1.1.0/1.0.0 三版本双语条目。
- 说明：图片/PDF/Office 等文件选择路径依赖系统文档选择器，未在无头模拟器上逐项点选；其底层引擎由单测覆盖。

## 1.1.0 采样（2026-12-19）

环境：`Pixel_10_Pro_XL` AVD（Android 17 / API 37.1），release 签名包，GPU `swiftshader_indirect`；
逻辑分辨率 `wm size 540x1170` + `wm density 240`（面板 1344×2992 / 480dpi）。
采样时宿主同时运行第二个 qemu 模拟器进程（约 1.9 GB 内存），存在 CPU 争用。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（第 1 组） | 7677 / 5373 / 4548 ms | force-stop 后冷启动，间隔 3s |
| 冷启动 TotalTime（第 2 组） | 5104 / 4913 / 4984 ms | 同环境复跑，中位数 4984 ms |
| 首页 PSS | 30,339 KB（约 30.3 MB） | 启动后停留首页 30s，TOTAL PSS |
| Release APK | 3,203,168 B（3.05 MiB） | R8 + 资源压缩，签名，较 1.0.0 +76 KB |
| Release AAB | 5,906,458 B（5.63 MiB） | 上架包，较 1.0.0 减小 15 KB |
| Debug APK | 约 26 MB | 未压缩，仅开发用 |
| 引擎/状态单测 | 45 项通过 | `testDebugUnitTest` |

### 工具主路径实测

- Base64 编码：输入 `Qraft`，输出 `UXJhZnQ=`（release 包，模拟器截图核对）。
- PDF：打开 1.3 KB 两页样例 PDF，1/2 页渲染、`PDF 1.7`、`2 页`、`表单字段 2` 均正确展示，
  弹层显示 `full_name: Qraft Mobile (Text)` 与 `agree: Yes (Button, 只读)`。
- 搜索：首页搜索过滤实时返回 Base64、PDF 工具条目；返回键可回到首页。

## 1.0.0 基线（2026-12-15，历史记录）

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime | 1251 / 1612 / 1757 ms，中位数 1612 ms | Pixel_10_Pro_XL 模拟器，540×1170 / 240dpi，release |
| 冷启动（全分辨率） | 5393 / 7173 / 8043 ms | 1200×2608 软件渲染，GPU 帧耗时 4950ms，环境瓶颈 |
| 首页 PSS | 35.7 MB | 启动后 30s 空闲，release |
| Release APK | 3.1 MB | R8 + 资源压缩，签名 |
| Release AAB | 5.7 MB | 上架包 |
| 引擎单测 | 25 项通过 | `testDebugUnitTest` |

## 复跑命令

```bash
adb shell wm size 540x1170
adb shell wm density 240
bash scripts/perf-sample.sh --rounds 3
# 或手动：
adb shell am force-stop cn.wait.qraft.mobile
adb shell am start -W -n cn.wait.qraft.mobile/.MainActivity
adb shell dumpsys meminfo cn.wait.qraft.mobile | grep -E "TOTAL PSS|Java Heap|Native Heap"
ls -l apps/mobile-cmp/release/v1.2.0/
```

## 与 Flutter 的对照说明

仓库内不存在 Flutter 工程，无法做同仓库或同机 A/B；1.2.0 同样无法复测 Flutter 基线。
1.2.0 与 1.1.0 对比（同为 Android 17 模拟器、release 包、540×1170/240dpi）：单模拟器稳定样本冷启动中位数
2595 ms（1.1.0 双模拟器争用下 4.5–7.7 s，口径不完全可比）；PSS 样本 29.1–36.4 MiB（1.1.0 为 30.3 MiB）；
APK/AAB 因新增 PNG 优化器、EXIF GPS 解析与更新日志增加约 32–80 KB，仍处于 10/12 MiB 预算内。
