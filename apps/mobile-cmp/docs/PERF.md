# 性能采样（Qraft Mobile）

> 1.11.0 在 1.10.0 基础上把大数进制转换、文本统计与语言识别、Base64/URL 编码等热路径改为线性/平台实现，
> 并把工具页重计算统一移出主线程；2026-12-27 本轮环境没有连接模拟器/真机，设备启动与 PSS 沿用 1.10.0 采样。

## 1.11.0 开发基准（2026-12-27）

JVM 单测同进程基准（`PerformanceRegressionTest`，JDK 21 / Gradle 单测进程，非设备测量）：

| 场景 | 旧实现 | 新实现 | 说明 |
| --- | --- | --- | --- |
| 50k 位二进制 → 十进制 | 3,305 ms | — | 逐字符 `mulSmall`/`addSmall` + 长除 |
| 100k 位二进制 → 十进制 | 未直接测量（按 50k 约 3.3s 及 O(n²) 趋势推算为秒级） | 69 ms（单次转换测时；往返校验另计） | 平台 `BigInteger`；结果 30,103 位，再转回二进制逐位一致 |
| 编解码/统计热路径 | 每次调用编译 3 个 `Regex`、`filterNot` 复制中间字符串、逐字符 `toString()` 编码 | 预编译/单趟/两趟索引扫描 | Base64 256 KiB 往返、代理对 URL 编码、正则缓存隔离纳入回归用例 |

工具页响应性改动（无法用单测量化，以代码路径与编译回归覆盖）：

- Base64/GZip/HTML/JWT/HMAC/证书/公钥/进制转换/JSON 树与格式嗅探/JSON 数组表格进入 `rememberComputation` 后台防抖；
- 文本编辑器查找匹配计数改为后台防抖，语言识别只取前 4K 字符样本；
- `AndroidRuntime.init` 不再初始化 PDFBox assets，`PdfEditor` 首次使用时懒加载。

设备冷/温启动与 PSS 本轮未重采样（无连接设备），待有设备环境后按下方口径复测；发布相关采样数据见 1.10.0。

## 口径

- 设备：Android 模拟器 / 真机需在结果中注明型号、系统版本、构建类型与宿主负载。
- 冷启动：`adb shell am force-stop cn.wait.qraft.mobile` 后 `am start -W`，取 `TotalTime`。
- 内存：启动并停留首页 30s 后 `adb shell dumpsys meminfo cn.wait.qraft.mobile`，取 `TOTAL PSS`。
- 安装包：`release/v<version>/Qraft-<version>-universal.apk` 字节数。
- 工具切换：首页 → Base64 → 返回 → JSON，连续 5 次取中位数（可用 `am start -W` 近似或屏幕录制人工观察）。
- 温启动（1.5.0 起）：后台存活时回到桌面（HOME）再 `am start -W`，取 `TotalTime`。

## 1.10.0 采样（2026-12-27 本地 / 2026-12-26 UTC）

环境：`PiggyTest_B` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名通用包（`1.10.0` / 12，
commit `5580ec55`），软件渲染，逻辑分辨率 540×1170 / 240dpi，单模拟器 `emulator-5554`；宿主同时存在并行构建，
正式采样窗口 CPU 57% → 48%。安装后预热启动并静置，再运行 `scripts/perf-sample.sh --rounds 3`。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 3781 / 3733 / 3933 ms，中位数 3781 ms | 同一模拟器宿主 100% 负载下另测 4086–4856 ms，读数受宿主争用主导 |
| 温启动 TotalTime（3 轮） | 3005 / 212 / 302 ms，中位数 302 ms | 首轮受模拟器调度抖动，后两轮 212 / 302 ms |
| 首页 TOTAL PSS | 37,986 KB（约 37.1 MiB） | 同模拟器关闭「栏背景模糊」采样为 36,179 KB（-1,807 KB） |
| Release 通用 APK | 5,005,924 B（4.77 MiB） | commit `5580ec55`，SHA-256 `acbe68e7…`，预算 10 MiB 内 |
| 分 ABI APK | 4,953,637–4,956,512 B | 4 个 ABI 均在 8 MiB 预算内 |
| Release AAB | 9,430,164 B（8.99 MiB） | SHA-256 `9a42ffc4…`，预算 12 MiB 内 |
| 引擎/状态/二进制单测 | 235 项通过 | 1.9.0 的 207 项 + BLAKE3/EdDSA、文件能力、Myers 差异、分类色与动效等 28 项 |

### 1.10.0 与 1.9.0 同负载 A/B（`Pixel_10_Pro_XL` AVD，宿主 100%）

同一模拟器、同一时段交替安装 1.9.0 与 1.10.0 通用包（均先预热再 force-stop 采样）：

| 版本 | 冷启动 TotalTime（2 轮） | 首页 TOTAL PSS |
| --- | --- | --- |
| 1.10.0（12） | 4086 / 4856 ms | 35,030 KB |
| 1.9.0（11） | 3836 / 4507 ms | 33,579 KB |

同负载下 1.10.0 冷启动高约 4%–8%、PSS 高 4.3%，主要来自默认开启的 OS4 栏模糊（同模拟器关闭后 PSS 下降 1.8 MB）与新增功能/依赖；
本轮不宣称设备冷启动或 PSS 优于 1.9.0。热路径收益由线性空间 Myers、后台高亮与去正则重复编译的单测/基准覆盖；
仓库无 Flutter 工程，无法做 Flutter 同机 A/B。

### 1.10.0 走查记录（release 包，`emulator-5554`）

- 首页：46 工具 · 8 分类、分类识别色、搜索胶囊与 OS4 玻璃底栏渲染正常；无溢出遮挡。
- 搜索：输入 `json` 返回 4 条结果（JSON 格式化器 / JSON ↔ CSV / JSON 数组到表格 / JWT 编解码器），清空恢复首页。
- Base64：输入 `hello` 实时输出 `aGVsbG8=`；哈希页展示 MD5/SHA-1/256/384/512/BLAKE3 摘要，工具描述已同步 BLAKE3。
- 主题设置：浅色/深色预览卡切换即时生效，设置页在深色主题下为 `#101010` 画布与卡片层级，无溢出。
- 设置 → 关于：显示 `版本 1.10.0 (12)`；更新日志首条为 `v1.10.0 / 2026-12-27` 双语条目。
- 走查修复：关于页开源许可行由单行挤压改为名称/许可两行排版，`PDFBox-Android` 不再逐字换行；复拍确认无裁切。
- logcat 无 `FATAL EXCEPTION` 或应用异常；返回栈与底部导航切换正常。

## 1.9.0 采样（2026-12-21 UTC）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名通用包，
软件渲染，逻辑分辨率 540×1170 / 240dpi，单模拟器 `emulator-5554`；安装后预热启动并静置，再运行
`scripts/perf-sample.sh --serial emulator-5554 --rounds 3`。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 2118 / 2060 / 2154 ms，中位数 2118 ms | 同模拟器先装 1.8.1 包对照：4569 / 4478 / 4516 ms，中位 4516 ms（-53.1%） |
| 温启动 TotalTime（3 轮） | 290 / 470 / 651 ms，中位数 470 ms | 1.8.1 同模拟器：438 / 314 / 282 ms，中位 314 ms；受模拟器调度波动影响，仍为同一量级 |
| 首页 TOTAL PSS | 30,442 KB（约 29.7 MiB） | 1.8.1 同模拟器：35,885 KB（-15.2%） |
| Release 通用 APK | 4,973,156 B（4.74 MiB） | 1.8.1：4,956,772 B（+16,384 B / +0.33%） |
| 分 ABI APK | 4,920,869–4,923,595 B | 4 个 ABI 均在 8 MiB 预算内 |
| Release AAB | 9,352,139 B（8.92 MiB） | 1.8.1：9,319,139 B（+33,000 B / +0.35%） |
| 引擎/状态/二进制单测 | 207 项通过 | 1.9.0 新增 6 项交互策略、错误本地化与 IP 语言参数用例 |

### 1.9.0 走查记录（release 包，`emulator-5554`）

- 安装后主路径：中文首页 46 工具/8 分类与 OS4 玻璃底栏渲染正常；设置页切换 English 后 chrome 与工具描述立即切换；主题设置页滚动到「手势与触感」区域无溢出。
- 设置接线：关闭「预测返回手势」「触感反馈」后强制停止并重启，两项保持关闭且「自定义触感」隐藏；关闭预测返回时硬件返回键仍可正常从主题设置返回设置页。
- 错误本地化：英文界面进入 Base64 转换器切到 Decode 输入 `A`，底部错误卡显示 `Invalid Base64 length`（中文源异常经 `localizeError` 映射）。
- 恢复：重新开启预测返回与触感反馈并切回简体中文，返回首页正常；无崩溃、无 JS/Compose 错误日志。

## 1.8.0 采样（2026-12-20 UTC / 2026-12-21 本地）

环境：`PiggyTest_B` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名通用包，
软件渲染，逻辑分辨率 540×1170 / 240dpi，单模拟器；安装后先完成一次启动并静置，再运行
`scripts/perf-sample.sh --serial emulator-5556 --rounds 3`（首轮未预热样本因安装后首次运行波动
为冷启动中位 1985 ms / PSS 50,202 KB，不计入定稿）。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 2424 / 1551 / 1519 ms，中位数 1551 ms | 同模拟器复测 1.7.0 release：1587 / 1700 / 1592 ms，中位 1592 ms（-2.6%）；首轮含安装后首次运行抖动 |
| 温启动 TotalTime（3 轮） | 130 / 143 / 168 ms，中位数 143 ms | 同模拟器 1.7.0：145 / 135 / 128 ms（+8 ms / +5.9%，同一量级） |
| 首页 TOTAL PSS | 41,210 KB（约 40.2 MiB） | 同模拟器 1.7.0：39,131 KB（+2,079 KB / +5.3%）；OS4 玻璃底栏与新增 blur/glass/material/preference 模块的开销；已关闭相邻主页签预组合（`beyondViewportPageCount = 0`） |
| Release 通用 APK | 4,956,732 B（4.73 MiB） | 预算 10 MiB 内 |
| 分 ABI APK | 4,904,445–4,907,320 B | 各含对应 ABI 原生库，预算 8 MiB 内 |
| Release AAB | 9,318,133 B（8.89 MiB） | 预算 12 MiB 内 |
| 引擎/状态/二进制单测 | 201 项通过 | 1.8.0 新增设置边界/旧键兼容/外观枚举持久化 3 项 |

优化与变更：`HorizontalPager` 关闭相邻页面预组合，减少首屏组合与图形内存；OS4 玻璃顶底栏在
`blurBars=false` 或 Android 13 以下/无运行时着色器时降级纯色，不创建背景记录图层；候选颜色方案
通过 `ThemeController` 记忆化，主题切换不重建内容树；搜索与编辑器全部改用 Miuix `TextField`，
重计算仍走后台协程防抖。

### 工具主路径实测（release 包，隔离模拟器 `emulator-5556`）

- 首页（默认浅色）：46 工具 · 8 分类、46dp 搜索胶囊、分类胶囊、收藏分组卡片与 OS4 玻璃胶囊底栏渲染正常，无溢出遮挡。
- 搜索：输入 `json` 实时显示 4 条结果（JSON 格式化器 / JSON↔CSV / JSON 数组到表格 / JWT 解码器），清空按钮恢复首页；快速连续输入不再丢字符。
- 设置 / 主题设置：分组卡片、明暗预览卡、主题色下拉（Miuix 弹层）、主题切换与持久化正常；暗色主题（#101010 画布 + surfaceContainer 卡片）无溢出。
- Base64 工具：暗色下工具页配置区、等宽输入 `hello` 与实时结果 `aGVsbG8=` 正常，返回与收藏按钮可交互。
- 边界：模拟器验证期间另一外部 adb 会话曾强制拉起 `cn.wait.waithome.cmp` 抢占前台，确认与本应用无关；后续性能与走查均切换到独立 AVD `PiggyTest_B`。

## 1.7.0 采样（2026-12-20）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名通用包，
软件渲染，逻辑分辨率 540×1170 / 240dpi，`scripts/perf-sample.sh --rounds 3`。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 1641 / 2070 / 1763 ms，中位数 1763 ms | 优于 1.6.0 的 2275 ms（-22.5%）；Miuix 原生主题与卡片列表减少组合层级 |
| 温启动 TotalTime（3 轮） | 165 / 224 / 248 ms | 与 1.6.0（154 / 199 ms）处于同一量级 |
| 首页 TOTAL PSS | 30,361 KB（约 29.6 MiB） | 低于 1.6.0 的 31,221 KB（-2.8%） |
| Release 通用 APK | 4,856,883 B（4.63 MiB） | 含 PDFBox-Android（表单/批注）与白名单网络配置；预算 10 MiB 内 |
| 分 ABI APK | 4,804,596–4,857,471 B | 各含对应 ABI 原生库，预算 8 MiB 内 |
| Release AAB | 8,830,473 B（8.42 MiB） | 预算 12 MiB 内 |
| 引擎/状态/二进制单测 | 197 项通过 | 1.7.0 新增 26 项（PNG/IP/PDF/DOCX/Markdown） |

优化与变更：主题色板改由 Miuix `lightColorScheme/darkColorScheme` 同源派生、首页分组卡片按分类聚合渲染；
PDFBox 资源在 Application 启动时初始化但不进入首页路径（工具页首次使用才加载 PDF 解析类）；
IP 归属地仅用户点击时联网；其余工具保持完全离线。模拟器 540×1170 实拍明/暗首页、Base64 工具页、设置页无溢出遮挡。

## 1.6.0 采样（2026-12-20）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名通用包，
软件渲染，逻辑分辨率 540×1170 / 240dpi，单模拟器，`scripts/perf-sample.sh --rounds 3`。
采样期间宿主同时运行其他构建任务（CPU 负载 42%–100%），故记录多次采样区间，不宣称空载定稿。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 采样 C：2495 / 2398 / 2660 ms，中位 2495 ms（宿主 42%）；采样 D：2722 / 2183 / 2275 ms，中位 2275 ms（宿主 51%–100%） | 与 1.5.0 中位 2257 ms 基本持平（D 中位 +0.8%，负载噪声内） |
| 温启动 TotalTime（3 轮） | 采样 C：126 / 154 / 223 ms，中位 154 ms；采样 D：141 / 199 / 207 ms | 优于/持平 1.5.0 的 162 / 131 / 215 ms |
| 首页 TOTAL PSS | 31,221 KB（约 30.5 MiB，采样 C） | 1.5.0 为 30,752 KB（+469 KB / +1.5%，处于历史 29.1–36.4 MiB 波动区间）；采样 D 35,382 KB（宿主 100% 负载） |
| Release 通用 APK | 2,626,745 B（2.51 MiB） | SHA-256 `f922d79b…` |
| 分 ABI APK | armeabi-v7a 2,574,458 B / arm64-v8a 2,577,184 B / x86 2,575,538 B / x86_64 2,577,333 B | 各含对应 ABI 原生库，约 2.46 MiB |
| Release AAB | 6,081,314 B（5.80 MiB） | SHA-256 `f1e9f15e…` |
| 引擎/状态/二进制单测 | 171 项通过 | 新增 7 个测试类 48 项（文本比较/文件夹/图片/JSON/YAML/TOML/Markdown） |

优化与变更：搜索索引保持首次搜索惰性构建；新增引擎（JMESPath、YAML/TOML 文档解析、Markdown 数学/Mermaid）均为工具页按需初始化，
不进入冷启动路径；芯片/底栏选中态使用轻量 `animateColorAsState`；依赖升级 kotlinx-datetime 0.9 并启用 core library desugaring（minSdk 24）。

### 工具主路径实测（release 包，模拟器）

- 首页：明色与系统深色切换均正常，46 工具 · 8 分类、搜索、分类、收藏与悬浮底栏无溢出遮挡；底栏柔和投影与选中胶囊正常。
- JSON 格式化器：转换模式输入 `[1,2]` 输出 YAML `- 1` / `- 2`；查询模式提供 JSONPath / JMESPath 切换；配置芯片在 540×1170 自动换行。
- Markdown 编辑器：打开含数学与 Mermaid 的 `.md` 文件，行内/块级公式（`a² + b² = c²`、`(a+b)/2 ≤ √(x²+y²)`）与
  Mermaid 流程图（矩形/菱形节点、实线/虚线箭头、边标签）、时序图（参与者和消息）均正确渲染。
- 文本比较（debug/release 同一引擎）：`hello world` vs `hello qraft` 行内仅高亮 `world`/`qraft`，行号、增删计数与复制按钮正常。
- 文件夹分析器：检查单文件模式读取 `qraft-sample.txt` 显示分类「文档」、UTF-8、2 行 / 8 词 / 27 字符、SHA-256 与预览。
- 设置 → 关于：显示 `版本 1.6.0 (7)`；更新日志首条为 `v1.6.0 / 2026-12-20` 双语条目。
- 说明：图片批量 ZIP、JWT RS/ES 等依赖文件选择器的路径由引擎单测覆盖，未在无头模拟器逐项点选。

## 1.5.0 采样（2026-12-20）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名包，
GPU `swiftshader_indirect`，逻辑分辨率 540×1170 / 240dpi，单模拟器，`scripts/perf-sample.sh --rounds 3`。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 2405 / 2257 / 2232 ms，中位数 2257 ms | force-stop 后冷启动；低于 1.4.0 中位数 3348 ms |
| 温启动 TotalTime（3 轮） | 162 / 131 / 215 ms | HOME 后回前台，进程存活 |
| 首页 TOTAL PSS | 30,752 KB（约 30.0 MiB） | 启动后停留 10s，TOTAL PSS；1.4.0 为 30,260 KB |
| Release 通用 APK | 2,481,566 B（2.37 MiB） | 含全 ABI，SHA-256 `f4ae5ec6…` |
| 分 ABI APK | armeabi-v7a / arm64-v8a / x86 / x86_64 各约 2.4 MiB | 均含对应 `libandroidx.graphics.path.so` |
| Release AAB | 5,721,132 B（5.46 MiB） | SHA-256 `676156fa…` |
| 引擎/状态/二进制单测 | 123 项通过 | 新增 `CapabilityUpgradeTest` 12 项（HMAC/OTP/JWT/正则/进制/时区/JSON/SQL/文件夹/PNG） |

优化项：搜索索引改为首次搜索时惰性构建，冷启动主线程不再预计算 48 个目录条目的 lowercase 与搜索串；
`OptionChips` 改为 `FlowRow` 只按可见行排版；格式化器空输入不再触发解析异常。

### 工具主路径实测（release 包，模拟器）

- 首页：`46 工具 · 8 分类`、搜索、分类、收藏与列表渲染正常；暗色主题（系统 dark）与浅色一致。
- JSON 格式化器：配置区 5 个模式、6 种键排序 chip 在 540×1170 窄屏自动换行、无裁切；空输入不再显示
  `JSON 不能为空` 错误卡；修复入口与结果面板正常。
- 设置 → 关于：显示 `版本 1.5.0 (6)`；更新日志首条为 `v1.5.0 / 2026-12-20` 双语条目。
- 说明：图片批量 ZIP、文件夹正则、JWT RS/ES 等依赖文件选择器的路径由引擎单测覆盖，未在无头模拟器逐项点选。

## 1.4.0 采样（2026-12-20）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37），release 签名包，
GPU `swiftshader_indirect`，逻辑分辨率 540×1170 / 240dpi，单模拟器，`scripts/perf-sample.sh --rounds 3`。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（3 轮） | 3348 / 3354 / 2807 ms，中位数 3348 ms | force-stop 后冷启动，模拟器同环境 |
| 首页 TOTAL PSS | 30,260 KB（约 29.6 MiB） | 启动后停留 10s，TOTAL PSS |
| Release APK | 2,465,182 B（2.35 MiB） | 签名通用包，SHA-256 `fdd1f0c3…` |
| Release AAB | 5,671,867 B（5.41 MiB） | 上架包，SHA-256 `cb089db9…` |
| 引擎/状态/二进制单测 | 111 项通过 | 含 JSON 修复/树/排序、35 项文本处理、Cron 秒级/时区、JSON-CSV、CSS 命名色、IP 详情、图片抖动等 |

优化项：工具搜索索引启动时预计算，首页收藏/过滤/分组按输入与收藏缓存；图片批量与后台转换复用同一
`convertBitmap` 并回收解码/缩放位图；PNG 量化直接在像素数组完成（不再创建整张中间位图），
并提供可选 Floyd–Steinberg 抖动；清理多余 `runCatching`、无用表达式与恒真条件告警。

### 工具主路径实测（release 包，模拟器）

- 首页：`46 工具 · 8 分类`、搜索框、分类筛选、收藏区与列表正常。
- 搜索：输入 `json` 实时返回 4 个结果且底栏保持可见；首页索引缓存后结果顺序稳定。
- JSON 格式化器：输入 `[1,2]` 输出格式化 JSON；切换「树视图」展示 `[array]` 与 `[0]`/`[1]` 节点；
  配置区提供 6 种键排序与显式「修复 JSON」入口。
- Cron：切换「包含秒（6 字段）」对 5 字段输入给出明确校验错误；输入 `0 */10 * * * *` 解析为
  「第 0 秒，每 10 分钟」并展示 6 个字段标签；时区选项含本地/UTC/Asia/Shanghai 等 21 项。
- 设置 → 关于：显示 `版本 1.4.0 (5)`，进入更新日志可见 v1.4.0 与历史版本双语条目。
- 说明：图片批量/精确宽度、Markdown 文件读写、重复检测 TSV 导出依赖系统文档选择器，未在无头模拟器逐项点选；
  底层引擎由单测覆盖。

## 1.3.0 采样（2026-12-19）

环境：`Pixel_10_Pro_XL` AVD（`sdk_gphone16k_x86_64` / Android 17 / API 37.1），release 签名包，
GPU `swiftshader_indirect`，逻辑分辨率 `wm size 540x1170` + `wm density 240`，单模拟器。
采样工具为 `scripts/perf-sample.sh --rounds 3`。采样期间宿主 CPU 占用率为 **100%**（并行构建/测试争用），
因此冷启动读数显著高于 1.2.0 的稳定样本，仅作同环境相对参考，不宣称空载定稿。

| 指标 | 值 | 备注 |
| --- | --- | --- |
| 冷启动 TotalTime（采样 A） | 4507 / 3560 / 3866 ms，中位数 3866 ms | 宿主高负载 |
| 冷启动 TotalTime（采样 B） | 8511 / 7929 / 4883 ms，中位数 7929 ms | 宿主持续 100% 负载，软件渲染抖动明显 |
| 首页 TOTAL PSS（采样 A） | 32,913 KB（约 32.1 MiB） | 停留 10s；1.2.0 样本区间 29.1–36.4 MiB |
| 首页 TOTAL PSS（采样 B） | 33,725 KB（约 32.9 MiB） | 同口径复跑，内存占用与 1.2.0 持平 |
| Release APK | 2,416,030 B（2.30 MiB） | R8 后较 1.2.0 减小约 0.8 MiB，SHA-256 `344db6a7…` |
| Release AAB | 5,545,597 B（5.29 MiB） | SHA-256 `eca17fd4…` |
| 引擎/状态/二进制单测 | 83 项通过 | `testDebugUnitTest --rerun-tasks`，含密钥/证书、语法高亮、图像、Office、AES WebCrypto 互通等 |

优化项：AES 的 PBKDF2 由每轮新建 JCA Mac 改为复用单个 `Mac` 的 RFC 2898 循环（100k 迭代实测由秒级降到亚秒级）；
格式化、文本比较、Markdown HTML、Cron、Hash、Regex 等输入计算在 `Dispatchers.Default` 防抖执行；
图片解码/转换/压缩、Office/PDF/视频解析与编码移出主线程；APK 体积因 R8 更充分裁剪与资源压缩而下降。

### 工具主路径实测（release 包，模拟器）

- 首页：标题「工具箱 / 46 工具 · 8 分类」、搜索框、分类过滤、收藏区与列表渲染正常；浅色与暗色观感正常。
- Base64：输入 `Qraft` 实时输出 `UXJhZnQ=`。
- 深色模式：在 Base64 页保持输入 `Qraft`，切换系统深色模式后输入与结果均保留（主题色板状态化且不再重建内容树）。
- 搜索：输入 `json` 显示 4 个结果且底栏保持可见；清除查询、切换标签与确认弹窗交互正常。
- 设置：清空最近使用弹出确认对话框；浅色/深色切换即时生效；关于页版本 `1.3.0 (4)`。
- 文本编辑器：全高编辑区输入正常；高亮自动模式、查找替换面板展开正常。
- AES：口令加密生成 Base64 信封（`D/k+MwwGZPmB/...`），界面显示处理中并在后台完成。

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
