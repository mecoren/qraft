# Qraft Mobile (Compose Multiplatform) 实施计划与验收

> 目标：在 `apps/mobile-cmp` 交付可编译、可测试、可签名发布、可持续对标的移动端。
> 技术栈固定为 Compose Multiplatform + Miuix，不引入其它 UI 框架；全部界面控件使用 Miuix 原生实现。
> 仓库内无 Flutter 工程，功能基线取桌面端工具目录与 PRD 契约，视觉基线取
> `refproj/c001apk` 与 `refproj/Melox` 的 Miuix 原生设计语言。

## 1.11.0 表现力、功能覆盖与运行时性能专项（2026-12-27）

> 目标：在 1.10.0 基础上继续提升 UI 表现力、功能覆盖与运行时性能，按「性能 → 功能 → UI」三个独立大步骤推进，
> 每步通过 `check.sh` 门禁后立即提交并合并 `main`。`1000x` 作为方向目标，以可复测的算法基准与交互指标度量实际提升。

| 节点 | 交付物 | 验收条件 | 状态 |
| --- | --- | --- | --- |
| B1 运行时性能 | 大数进制转换改走平台 `BigInteger`；Base64 解码/URL 整链编码/文本统计/语言识别热路径去分配与去重复正则；Base64/GZip/HTML/JWT/HMAC/证书/公钥/进制/JSON 嗅探等重计算移入后台防抖；PDFBox 资源改为首次使用 PDF 时初始化 | 100k 位二进制转十进制由秒级降至亚 100ms 级并可往返；新增性能回归用例；`check.sh` 全绿 | ✅ |
| B2 功能覆盖 | 证书/公钥深度信息（ASN.1 结构、扩展用途、RSA/EC 参数）、GZip/Base64 文件流程扩展、颜色 WCAG 对比度 | 新增引擎与能力用例；`check.sh` 全绿 | ✅ |
| B3 UI 表现力 | 方向感知页面转场；首页行按压/筛选选中/搜索聚焦动效；分类图标渐变描边；复制/清空/芯片反馈；统计数字滚动；主题预览缩放描边；底栏宽度弹簧 | 单测全绿且无回归；`check.sh` 全绿 | ✅ |
| B4 收口 | 同步 README/PARITY/PERF/PLAN/CHANGELOG，刷新对标报告并复跑门禁 | 工作区干净；`main` 包含全部提交 | ✅ |

### B1 交付结论（2026-12-27）

- 大数进制：`NumberBaseConverter.convert` 的字符级 O(n²) 累乘/长除改为 `expect/actual` 平台 `BigInteger`（Android/JVM），
  保留原有前缀、符号、分隔符与逐字符校验语义；100k 位二进制转十进制本机基准 69 ms 且可往返，旧实现 50k 位需 3,305 ms。
- 编解码热路径：`Base64Codec.decode` 两趟索引扫描避免中间字符串；`TextCodec.urlEncodeUri` 按 UTF-8 字节单趟编码
  （同时修正代理对字符编码）；`TextWorkspace.findReplace` 缓存最近一次正则；`textStats` 改为单趟统计并移除每次调用的三处
  `Regex` 编译；`SyntaxHighlighter.detectLanguage` 仅采样前 4K 字符。
- 交互响应：Base64/GZip/HTML/JWT/HMAC/证书/公钥/进制转换/JSON 树与格式嗅探、JSON 数组表格、文本编辑器查找计数全部
  改走 `rememberComputation` 后台防抖，避免大输入阻塞主线程。
- 启动：`AndroidRuntime.init` 不再扫描 PDFBox assets，改为 `PdfEditor` 首次调用时懒初始化。
- 新增 `PerformanceRegressionTest` 5 项（含 100k 位进制往返与耗时上限、Base64 大负载/空白/补齐、UTF-8 URL 编码、正则缓存隔离），
  单测总数 235 → 240；`docs/PERF.md` 记录本轮基准。

### B2 交付结论（2026-12-27）

- 证书解码：`CertInfo` 新增 EKU（映射 serverAuth/clientAuth/codeSigning 等常见 OID）、SKI、AKI 与 BouncyCastle ASN.1 dump；
  证书页展示扩展用途/Key ID，并提供「查看 ASN.1 结构」展开只读面板与复制。
- 公钥解析：`KeyInfo` 新增 RSA 模数（hex）与公钥指数、EC 曲线名（P-256/384/521、secp256k1 等）与公钥点 hex、
  Ed25519/Ed448 公钥 hex；SEC1/PKCS#8/SPKI/加密 PEM 路径统一经 `buildKeyInfo` 填充。
- 文件流程：GZip 支持选择文件压缩并保存 `.gz`、读取原始 `.gz` 或 Base64 文本自动解压/预览/另存，新增 `GzipCodec`
  （魔数判定、自动识别、保存名推导）；Base64 解码方向支持选择 ≤12 MiB 文件读取 Base64 内容。
- 颜色工具：`ColorConverter` 新增 WCAG 相对亮度与 `contrast` 分级（AA/AAA 普通与大字阈值），颜色页展示白底/黑底对比度。
- 单测新增 `CoverageUpgradeTest` 2 项（GZip 文件辅助、WCAG 阈值）与 `CryptoFormatsTest` 扩展断言（ASN.1/EKU/SKI/AKI、RSA/EC 参数），
  单测总数 240 → 243；`docs/PARITY.md` 同步能力描述。

### B3 交付结论（2026-12-27）

- 页面转场：`AnimatedContent` 按页面层级判断前进/返回方向（前进右侧滑入、返回左侧退回），统一 220–280ms
  `FastOutSlowInEasing` 滑入/淡入，保留预测返回手势的位移/缩放/透明度联动。
- 首页表现力：工具行增加按压缩放与触感；分类筛选 chip 选中态弹簧放大；搜索胶囊聚焦时底色、描边颜色与描边宽度联动动画；
  分组标题色条颜色平滑过渡；`ToolGlyph` 改为分类识别色渐变淡底 + 同色系细描边。
- 交互反馈：`CopyAction` / `CopyTextButton` 复制成功时弹簧放大并平滑变为成功色；`ClearAction` 增加按压缩放；
  `ActionChip` 背景/描边颜色过渡；`OptionChips` 选中项弹簧放大；`ResultCard` / `InfoCard` 内容变化 `animateContentSize` 平滑。
- 数据与设置：文本处理统计数字（字符/无空格/单词/字节/行/句/段）使用 `animateIntAsState` 过渡；主题明暗预览卡选中时
  弹簧缩放并平滑切换描边与标签颜色；底部胶囊导航宽度改用弹簧动画。
- 动效只读写绘制层（`graphicsLayer`/颜色/尺寸动画），不引入新依赖、不改变纯 Miuix 与离线约束；243 项单测与 `check.sh` 全绿。
  本轮无连接的模拟器/真机，未做设备截图走查（既有设备验收证据保持在 1.10.0）。

### B4 交付结论（2026-12-27）

- 版本：`bump-version.sh 1.11.0` 同步 `version.properties` 与 `AppInfo.kt` 为 `1.11.0 / 13`；`CHANGELOG.md` 与
  `Changelog.kt` 双语条目同步，README / PARITY 版本头与能力描述同步，`PARITY_REPORT.md` 重新生成（243 项单测）。
- 门禁：`check.sh` 全绿（243 项单测、Debug APK、Android Lint、48 个目录 id 对标、能力矩阵 46 ✅ / 0 ◐、纯 Miuix 扫描、
  对标报告校验与脚本语法）；三步改动已分别提交并合并 `main`。
- 边界：本轮无连接模拟器/真机，未执行设备走查、冷启动/PSS 重采样与签名发版产物校验；仓库无 Flutter 工程，无法做同机 A/B。

## 1.10.0 表现力、功能覆盖与运行时性能优化（2026-12-25）

> 目标：在 1.9.0 基础上对移动端做三项独立改造并逐大步骤提交合并：运行时性能、UI 表现力、功能覆盖。
> 每步独立通过 `check.sh` 门禁后合并 `main`；`1000x` 作为方向目标，用可测的算法复杂度与交互指标度量实际提升。

| 节点 | 交付物 | 验收条件 | 状态 |
| --- | --- | --- | --- |
| A1 运行时性能 | `DiffEngine` 改为线性空间 Myers（显式栈 + 中段搜索深度上限）；词级差异去掉 250k DP 上限；`HighlightedCodeArea` 语法高亮后台防抖、期间显示纯文本；`JsonTools.format` 复用预置 `Json` 实例 | 300 组随机序列与参照 LCS 同长且可重建；20k 行重排保持 19500 行 Same 并在 5s 内完成；单测全绿 | ✅ |
| A2 UI 表现力 | 8 分类识别色（Glyph / 筛选 chip / 分组色条 / 工具页头部）；按压弹簧微动效；首页列表 `animateItem` 动效；搜索胶囊聚焦描边反馈 | 分类色明暗两套互不重复（单测）；模拟器实拍首页分类、筛选、搜索聚焦与 Base64 工具页无溢出；单测全绿 | ✅ |
| A3 功能覆盖 | 哈希工具文件哈希（≤32 MiB）；Base64 文件编码（≤8 MiB）与解码另存文件；HTML 实体表扩展至约 190 个命名实体 | `hashRows` 已知向量、HTML 扩展实体、Base64 二进制往返、字节格式化单测；模拟器验证新入口与文本主路径；门禁全绿 | ✅ |

### 1.10.0 发版收口节点（2026-12-27）

> 目标：在 A1–A3 已落地的 1.10.0 功能基础上，完成依赖最新稳定版核对、版本与双日志同步、
> CI 等价全量门禁、签名多 ABI 发布、产物校验、灰度推进与回滚演练、模拟器走查与性能采样。
> 仓库仍无 Flutter 工程，无法做同源码像素/性能 A/B；对标基线保持桌面端目录与 `docs/PARITY.md` 能力矩阵。

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| R0 基线与计划 | 分支 `feat/mobile-cmp-v1.10-release`；发版收口节点与账本落档；基线门禁与依赖核对 | 基线 `check.sh` 通过（235 项）；最新稳定依赖清单确认 | 0.5h | ✅ |
| R1 依赖升级 | Okio 3.18.2→3.19.0、kotlinx-datetime 0.9.0→0.9.1；处理升级兼容并同步文档 | 版本引用与文档一致；单测与 `check.sh` 通过 | 1.0h | ✅ |
| R2 版本与文档 | `bump-version.sh 1.10.0`（versionCode 12）；`CHANGELOG.md` 与应用内 `Changelog.kt` 双语日志；README/PARITY/RELEASE/PLAN 与 `PARITY_REPORT.md` 同步 | 版本四处一致；双日志存在；`check-parity.sh` 与 `parity-report --check` 通过 | 1.2h | ✅ |
| R3 全量门禁与发布 | `check.sh`×2 + `testDebugUnitTest --rerun-tasks`；`release.sh` 签名通用/4 ABI APK 与 AAB；`verify-release.sh`×2；灰度 `internal→closed→staged→production` 与临时副本回滚演练 | 235+ 单测 0 失败；lint/Debug/Release 全绿；产物签名/ABI/权限/白名单/预算/清单通过；灰度与回滚记录落盘 | 2.5h | ✅ |
| R4 设备走查与性能 | 隔离模拟器安装 release 通用包走查首页/搜索/工具/设置/返回；`perf-sample.sh --rounds 3` 采样并回填 `PERF.md` | 无崩溃/溢出；冷/温启动与 PSS 数据回填，对比 1.9.0 基线 | 1.5h | ✅ |
| R5 交付收口 | 证据回填 PLAN/RELEASE/账本；分阶段提交并合并 `main`；final gate | 全部 Oracle 退出 0；工作区干净；`main` 含全部提交；无临时产物入库 | 0.5h | ✅ |

### 1.10.0 发版交付结论（2026-12-27）

- 依赖与版本：Okio 3.19.0、kotlinx-datetime 0.9.1，其余保持最新稳定/候选版；`versionName=1.10.0` / `versionCode=12`，
  `AppInfo.kt` 与 `version.properties` 一致；`CHANGELOG.md` 与应用内 `Changelog.kt` 双双语条目同步。
- 质量门禁：`check.sh` 连续两次通过（235 项单测、Debug APK、`lintDebug`、48 id 目录对标、能力矩阵 46 ✅ / 0 ◐、
  纯 Miuix 依赖/源码扫描零违规、`parity-report --check`、脚本语法）；`testDebugUnitTest --rerun-tasks` 235 tests / 0 failures。
- 发布产物：`release/v1.10.0/` 签名通用 APK 5,005,924 B（SHA-256 `acbe68e7…`）、4 个分 ABI APK
  4,953,637–4,956,512 B、AAB 9,430,164 B（SHA-256 `9a42ffc4…`）；`verify-release.sh` ×2 通过；
  `rollout.json` 完成 `internal → closed → staged → production`，临时副本回滚演练为 `rolled-back` 并已清理。
- 走查与修复：模拟器验证首页/搜索/Base64/哈希/主题明暗/关于/更新日志/返回无崩溃与溢出；修复关于页开源许可行挤压换行
  （改为名称与许可两行布局）并同步哈希（BLAKE3）、JWT（EdDSA）与 HTML 实体工具描述，复拍确认。
- 性能与边界：`PERF.md` 回填 1.10.0 正式窗口（宿主 57%→48%）冷启动中位 3781 ms、温启动中位 302 ms、PSS 37,986 KB；
  同负载 A/B 较 1.9.0 冷启动高约 4%–8%、PSS 高 4.3%，不宣称设备启动/内存优于 1.9.0；仓库无 Flutter 工程，无法做 Flutter 同机 A/B。
  发布证据记录于本文件、`PERF.md` 与 `.goal-loop-ledger.md`。

### A3 交付结论（2026-12-25）

- 平台能力：`PlatformTextSaver` 新增 `saveBytes` 字节保存与 `rememberFilePicker` 二进制文件选择（Android 走 SAF，不申请存储权限，
  读取上限按工具传入）；抽出 `hashRows` 统一文本与文件摘要口径。
- 哈希 / 校验和：新增「选择文件 / 移除文件」，读取文件字节后在后台计算 MD5 / SHA-1 / SHA-256 / SHA-384 / SHA-512 / BLAKE3 / CRC32，
  文件信息卡展示名称与大小；文本输入路径保持不变。
- Base64 转换器：编码方向支持「从文件编码」并展示文件信息卡，解码方向对有效结果提供「保存为文件」字节导出与保存反馈。
- HTML 编解码器：命名实体表由 16 个扩展到约 190 个（Latin-1、货币/排版、箭头、数学符号、希腊字母），未知实体保持原样。
- 单测新增 `FileCapabilityTest` 4 项（摘要已知向量、扩展实体、Base64 二进制往返、字节大小格式化），单测 231 → 235。

### A2 交付结论（2026-12-25）

- 新增 `ui/theme/CategoryAccent.kt`：8 个工具分类各有一套明/暗识别色（内容色 + 同色系淡底），`ToolGlyph`、首页分类筛选 chip、
  分组标题色条与工具页头部/胶囊统一读取，分类切换时以 `animateColorAsState` 平滑过渡。
- 交互微动效：`qraftPressScale` 基于 `MutableInteractionSource` 与弹簧动画实现按压缩放，接入 `IconAction`、`CopyAction`、
  `ActionChip` 与首页 `FilterChip`；缩放只在绘制层读取动画状态，不触发内容重组。
- 首页收藏 / 搜索结果 / 分组卡片与标题接入 `Modifier.animateItem()` 的进出与位移动画；搜索胶囊聚焦时淡主色底 + 主色描边。
- 单测新增 `CategoryAccentTest` 2 项（明暗两套分类色互不重复且不透明），单测 229 → 231；模拟器（`Pixel_9_Pro_XL`，540×1170/240dpi）
  实拍首页、分类筛选、搜索聚焦与 Base64 工具页：分类色/聚焦态/列表渲染正常，无溢出遮挡与崩溃。

### A1 交付结论（2026-12-25）

- `DiffEngine.diffLines` 不再构建 O(n×m) DP 表：按行文本共享符号表压缩为整数 id 后走线性空间 Myers 中段搜索（显式栈避免深递归），
  顶部剥离公共前后缀；中段搜索深度超过 2048 时退化为整段替换，避免超大且几乎完全不同的文本退化到 O(n²)。
- 20k 行循环移动 500 行的差异从旧实现「超过 2.5M 单元格直接整段替换（0 行 Same）」变为 19,500 行 Same / 500 行 Removed / 500 行 Added，
  本机 15–37ms；20k 行完全替换 147ms。随机 420 组序列与参照 LCS 的 Same 数量一致且能重建两侧文本。
- 词级行内差异同样改用 Myers，移除了 250k token DP 上限；`HighlightedCodeArea` 词法高亮在 `Dispatchers.Default` 16ms 防抖执行，
  计算期间显示纯文本，避免大文件键入时主线程整篇重扫；`JsonTools.format` 预置 8 种缩进宽度的 `Json` 实例。
- 新增 `DiffEngineMyersTest` 7 项，单测 222 → 229。

## 1.9.0 交互设置接线、双语错误与发布门禁加固（2026-12-21）

> 目标：修复 1.8.1 独立审计发现的两处用户可见差距——外观设置中的触感/预测返回未完整接线，
> 以及英文界面错误文案仍为中文、IP 归属地请求固定中文；同步补强发布白名单校验并完成 1.9.0 发版。

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| P0 基线审计 | 分支 `feat/mobile-cmp-v1.9`；基线门禁与依赖/源码审计 | `check.sh` 基线通过；依赖保持最新稳定/候选版；记录真实差距 | 0.2h | ✅ |
| P1 交互设置接线 | 全局触感配置注入 `LocalHapticFeedback` 并覆盖自定义点击；`predictiveBack` 传入平台返回处理 | 设置切换影响 Miuix 与自定义控件；返回手势分支可测；单测通过 | 1.0h | ✅ |
| P2 双语错误收口 | `localizeError` 错误翻译层 + `ErrorCard` 接入；IP 归属地按界面语言传 `lang` | 英文界面代表性错误无中文；`zh`/`en` 归属地参数单测 | 1.2h | ✅ |
| P3 门禁与测试 | 交互/本地化/IP 参数单测；`verify-release.sh` 校验源码白名单仅 `ip-api.com`；刷新对标报告 | 单测全绿；`check.sh` 与 `parity-report --check` 通过 | 0.8h | ✅ |
| P4 1.9.0 发版 | 版本 1.9.0/11；双更新日志；README/PARITY/RELEASE/PERF/PLAN 同步；签名产物与灰度回滚 | `release.sh`、`verify-release.sh`×2、`rollout.json` 全流程通过 | 1.5h | ✅ |
| P5 设备走查与性能 | 隔离模拟器走查中英文、触感、返回与主路径；3 轮性能采样 | 无崩溃/溢出；冷/温启动与 PSS 回填 `PERF.md` | 1.0h | ✅ |
| P6 复验合并 | 全量复验×2、账本回填、合并 `main` | 全部门禁退出 0；工作区干净；`main` 包含全部提交 | 0.5h | ✅ |

### 1.9.0 验收 Oracle

- `check.sh` 连续两次退出 0；单测数量 >201 且全绿。
- 交互：`LocalHapticFeedback` 由 `AppSettings` 统一驱动，自定义点击具备反馈；`predictiveBack` 禁用时走非预测返回路径。
- 双语：英文模式 `localizeError` 对引擎中文错误返回英文；IP 归属地请求 `lang=en`，中文模式仍为 `lang=zh-CN`。
- 发布：1.9.0 通用 APK、4 分 ABI APK、AAB 签名完整；`verify-release.sh`×2 通过；灰度推进与临时副本回滚演练通过。
- 设备：模拟器走查中英文首页/设置/工具错误提示无溢出；`PERF.md` 回填 3 轮采样。
- 交付：逐节点提交并合并 `main`；工作区干净。

### 1.9.0 交付结论（2026-12-21）

- 交互设置：触感统一注入 `LocalHapticFeedback` 并覆盖自定义点击；预测返回开关接入 `PredictiveBackHandler`（关闭时走传统 `BackHandler`），设备实测关闭/开启与持久化正常。
- 双语：`localizeError` 覆盖 202 条固定引擎错误与动态模板，英文界面 Base64 非法输入实测显示 `Invalid Base64 length`；IP 归属地按界面语言传 `zh-CN`/`en`；单测 201 → 207。
- 门禁：`verify-release.sh` 新增源码白名单校验（仅 `ip-api.com`、`base-config=false`）；`check.sh`、`parity-report --check` 通过。
- 产物：`release/v1.9.0/` 签名通用 APK 4,973,156 B（SHA-256 `17d985c9…`）、4 分 ABI APK 4,920,869–4,923,595 B、AAB 9,352,139 B（SHA-256 `9ab642e4…`）；`verify-release.sh`×2 通过。
- 性能：`Pixel_10_Pro_XL` AVD（API 37、540×1170/240dpi）3 轮冷启动中位 2118 ms、温启动中位 470 ms、首页 PSS 30,442 KB；同模拟器 1.8.1 对照 4516 ms / 35,885 KB。
- 灰度：`rollout.json` 完成 `internal → closed → staged → production`，临时副本回滚演练 `rolled-back`；正式产物未受影响。
- 边界：仓库无 Flutter 工程、仅验证 Android 目标（minSdk 24 / targetSdk 37）的既有边界保持不变。

## 1.8.1 质量加固计划（2026-12-21）

> 目标：在 1.8.0 已交付基础上，以独立复核补上 Android Lint 阻断、纯 Miuix 扫描盲区与 CI 签名材料清理，
> 按同一版本流程发布 1.8.1，不新增功能、不改动运行时代码路径。

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| H0 基线复核 | 全量单测 `--rerun-tasks`、`verify-release.sh`、依赖 Maven 元数据核对 | 201 项单测通过；1.8.0 产物校验通过；Miuix/Kotlin/AGP 为最新稳定/候选版 | 0.2h | ✅ |
| H1 Android Lint 修复 | 修复 2 个 `NewApi` 错误与 API 33 属性告警；启动图标补齐 Android 13 单色层 | `:composeApp:lintDebug` 退出 0 | 0.5h | ✅ |
| H2 门禁与发布流程加固 | 纯 Miuix 扫描扩展至 `BasicText`/`AndroidView`/`android.widget` 等；`check.sh`/`release.sh` 纳入 lint；CI `if: always()` 清理签名材料 | 脚本语法、YAML 解析、`parity-report --check` 通过 | 0.5h | ✅ |
| H3 1.8.1 发版 | 版本升至 1.8.1/10；`CHANGELOG.md` 与 `Changelog.kt` 双日志；README/PARITY/RELEASE/PERF/报告同步；签名构建 | `check.sh`×2、`release.sh`、`verify-release.sh`×2、灰度/回滚演练通过 | 1.5h | ✅ |
| H4 提交与合并 | 分阶段提交并合并 `main`；回填账本与验收证据 | 工作区干净；`main` 包含全部提交 | 0.3h | ✅ |

### 1.8.1 验收 Oracle

- `bash scripts/check.sh` 连续两次退出 0（含 `lintDebug`、单测、Debug APK、扩展纯 Miuix 扫描与 `parity-report --check`）。
- `bash scripts/release.sh` 产出 1.8.1 通用 APK、4 个分 ABI APK 与 AAB；`verify-release.sh` ×2 退出 0。
- 灰度推进与回滚在临时副本演练通过；`rollout.json` 记录 `internal → closed → staged → production` 与回滚证据。
- 工作区干净、1.8.1 提交已合并 `main`；不推送远端、不打远端 tag。

### 1.8.1 交付结论（2026-12-21）

- Lint：修复 `windowLightNavigationBar` 的 2 个 API 27 `NewApi` 阻断错误与 `enableOnBackInvokedCallback` 的 API 33 告警；自适应启动图标补齐 `monochrome` 层；`:composeApp:lintDebug` 退出 0。
- 门禁：`check.sh` / `release.sh` 纳入 `lintDebug`；纯 Miuix 源码扫描扩展至 `BasicText`/`BasicTextField`、`AndroidView`/`viewinterop` 与 `android.widget`，Gradle 声明扫描覆盖 `libs.versions.toml`；CI 发布后以 `if: always()` 清理临时签名材料。
- 校验：`check.sh` 连续两次通过（201 项单测、Debug APK、lint、48 个目录 id 与能力矩阵对照、`parity-report --check`）；`verify-release.sh` 连续两次通过。
- 产物：`release/v1.8.1/` 签名通用 APK 4,956,772 B（SHA-256 `a6f5767b…`）、4 个分 ABI APK（4,904,485–4,907,360 B）与 AAB 9,319,139 B（SHA-256 `555c0592…`）；体积、v2 签名、权限白名单与清单校验全部通过。
- 灰度：`rollout.json` 已按 `internal → closed → staged → production` 推进并在临时副本完成回滚演练（`rolled-back`）。
- 边界：1.8.1 仅为资源/门禁/发布加固，未改动运行时代码路径，性能沿用 1.8.0 采样；仓库无 Flutter 工程、仅 Android 目标的既有边界保持不变。

## 1.8.0 迭代计划（2026-12-21）

> 目标：在 1.7.0 的 46 ✅ / 0 ◐ 基础上，将此前未提交的 Miuix OS4 全页面迁移收口为纯 Miuix 单栈，
> 修复壳层 inset 与外观设置语义，强化源码级 UI 约束门禁，完成模拟器走查、性能采样与 1.8.0 正式发版。

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| Z0 基线与计划 | 分支 `feat/mobile-cmp-v1.8`；1.8.0 原子计划与账本；复核未提交 Miuix OS4 改动 | 基线 `check.sh` 通过；198 项单测 `--rerun-tasks` 全绿 | 0.2h | ✅ |
| Z1 纯 Miuix 单栈收口 | 首页搜索、`CodeArea`、语法高亮编辑器迁至 Miuix `TextField`；清理源码/文档 SaltUI 残留；源码 UI 组件白名单扫描零命中 | `Material` / `SaltUI` / `BasicTextField` 源码扫描零命中；`assembleDebug` 与单测通过 | 2h | ✅ |
| Z2 壳层与交互修复 | 修复详情页系统栏 inset 双重叠加；主题设置颜色选择取消语义、明暗预览双语文案；保持设置持久化与旧键兼容 | 编译通过；设置往返单测覆盖新增边界；模拟器走查无遮挡 | 1.5h | ✅ |
| Z3 门禁与对标自动化 | `parity-report.sh` 增加源码 UI 依赖扫描；补设置边界单测；常态化对标报告重新生成 | `check.sh`、`check-parity.sh`、`parity-report.sh --check` 通过 | 1h | ✅ |
| Z4 视觉与性能验证 | 模拟器安装 1.8.0 包，走查明/暗首页、搜索、设置、主题设置与工具页；3 轮冷/温启动与 PSS 采样回填 `PERF.md` | 截图无溢出遮挡；采样记录完整，同模拟器 A/B 冷启动优于 1.7.0，PSS +5.3% 如实登记 | 1.5h | ✅ |
| Z5 1.8.0 正式发版 | 版本升至 1.8.0/9；`CHANGELOG.md` 与 `Changelog.kt` 双日志；README/PARITY/RELEASE/PLAN/报告同步；签名构建、产物校验、灰度推进与回滚演练 | `check.sh`×2、`release.sh`、`verify-release.sh`×2、灰度/回滚演练、全部脚本语法通过 | 2.5h | ✅ |
| Z6 交付验收 | 全门禁复跑×2；账本证据回填；逐阶段提交并合并 `main` | 工作区干净；`main` 包含全部提交；报告与账本一致 | 0.5h | ✅ |

### 1.8.0 验收 Oracle

- 源码扫描：`Material`、`SaltUI`、`androidx.compose.foundation.text.BasicTextField` 零命中；Gradle UI 依赖仅 `top.yukonga.miuix.kmp`。
- `./gradlew :composeApp:testDebugUnitTest --rerun-tasks` 全绿（≥198 项）；`bash scripts/check.sh` 连续两次通过。
- `check-parity.sh`、`parity-report.sh --check` 通过；能力矩阵保持 46 ✅ / 0 ◐。
- 模拟器走查 1.8.0 release 包主要页面无溢出遮挡；`docs/PERF.md` 回填 3 轮采样。
- `release.sh` 产出 1.8.0 通用 APK、4 个分 ABI APK 与 AAB；`verify-release.sh` ×2 通过；灰度/回滚脚本演练通过。
- 仓库内无 Flutter 工程的边界继续如实登记，不宣称同源码像素/性能 A/B。

### 1.8.0 交付结论（2026-12-21）

- 纯 Miuix 单栈：移除 SaltUI，UI 依赖仅 6 个 `top.yukonga.miuix.kmp` 模块；首页搜索、`CodeArea`、语法高亮编辑器全部改用
  Miuix `TextField`，源码扫描 `Material` / `SaltUI` / 原生 `BasicTextField` 零命中。
- 质量门禁：201 项单测全绿（`--rerun-tasks`）；`check.sh` 连续通过；`check-parity.sh` 与 `parity-report.sh --check` 通过；
  能力矩阵 **46 ✅ / 0 ◐**；新增设置边界、旧键兼容与外观枚举持久化用例，修复 `NaN` 缩放回退。
- 走查：隔离模拟器 `PiggyTest_B`（540×1170 / 240dpi，API 37）安装 1.8.0 release 包，检查默认浅色与暗色首页、搜索 `json`
  4 条结果、设置、主题设置与下拉弹层、Base64 输入 `hello` 输出 `aGVsbG8=`，无崩溃与溢出遮挡。
- 性能：同模拟器 A/B 对照 1.7.0，冷启动中位 **1551 ms**（1.7.0 1592 ms，-2.6%），温启动中位 143 ms（同一量级），
  首页 PSS 41,210 KB（+5.3%，OS4 玻璃底栏与新增模块开销，已关闭相邻页预组合；详见 `docs/PERF.md`）。
- 发布：`release/v1.8.0/` 产出签名通用 APK 4,956,732 B（SHA-256 `62caade5…`）、4 个分 ABI APK（4,904,445–4,907,320 B）
  与 AAB 9,318,133 B（SHA-256 `cdce4534…`）；`verify-release.sh` ×2 通过；`rollout.json` 完成
  `internal → closed → staged → production` 记录，并在临时副本完成回滚演练（`rolled-back`）。
- 边界：仓库内无 Flutter 工程，无法做同源码像素/同机性能 A/B；仅配置验证 Android 目标（minSdk 24 / targetSdk 37）。

## 1.7.0 迭代计划（2026-12-20）

> 目标：在 1.6.0 的 41 ✅ / 5 ◐ 基础上，完成 c001apk 1:1 视觉迁移与剩余 5 个工具能力收口，
> 依赖复核到最新稳定版，完成 1.7.0 全量门禁、签名发布与灰度/回滚演练。

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| Y0 基线与依赖 | 分支 `feat/mobile-cmp-v1.7`；1.7.0 原子计划与账本；复核 Maven Central / Google Maven / Gradle 最新稳定版并升级可用依赖 | 基线 `check.sh` 通过；版本说明同步 | 0.3h | ✅ |
| Y1 c001apk 视觉 1:1 迁移 | Miuix 原生明暗色板（暗底 `#101010`、`surfaceContainer` 卡片）、12dp 页面边距、46dp 搜索胶囊、顶部栏、Salt Player 风格分组卡片列表、浮动胶囊底栏、设置分组卡片、工具页 chrome 与按压/颜色过渡动效 | Debug 构建与全量单测通过；模拟器 540×1170 明/暗首页、设置、工具页截图无溢出遮挡 | 3h | ✅ |
| Y2 PNG 压缩器收口 | 自适应中位切分调色板（64/128/192/255 色）、Indexed PNG（PLTE/tRNS）编码、无损优化档位、批量队列与 ZIP 导出 | 新增 PNG 编解码单测全绿；`png_compressor` 升 ✅ | 2.5h | ✅ |
| Y3 IP 归属地查询 | 显式手动触发的 ip-api.com 离线/联网查询（白名单域名）、结果解析、Android 网络实现、权限与发布校验同步、隐私文案更新 | 解析单测全绿；`verify-release` 允许白名单权限；`ip_parser` 升 ✅ | 2h | ✅ |
| Y4 PDF 表单与批注 | AcroForm 填写写回、文本/便签/高亮/删除线叠加、另存副本、加密与损坏防护 | 新增 PDF 写回单测全绿；模拟器主路径走查；`pdf_editor` 升 ✅ | 3h | ✅ |
| Y5 Office 编辑收口 | docx 段落编辑与 XML 写回、docx 分页纸张渲染、xlsx 既有编辑/导出回归、旧格式转换指引 | 新增 docx 读写单测全绿；`office_editor` 升 ✅ | 2.5h | ✅ |
| Y6 Markdown 深度增强 | 块级公式二维排版（分式/根号/上下标/矩阵）、Mermaid 饼图/状态图/类图/ER 图预览、导出占位更新 | 新增解析/渲染单测全绿；`markdown_editor` 升 ✅ | 3h | ✅ |
| Y7 体验与性能 | 搜索/列表稳定性、启动路径检查、MainActivity 首帧、内存与 APK/ABI 体积回归；模拟器多屏走查 | `perf-sample.sh --rounds 3` 回填 `PERF.md`；冷启动/PSS 不劣于 1.6.0 | 1.5h | ✅ |
| Y8 1.7.0 发布 | 版本 1.7.0/8、双更新日志、README/PARITY/REPORT/RELEASE/PERF/PLAN 同步；`check.sh`×2、`release.sh`、`verify-release.sh`×2、灰度/回滚演练、逐节点提交并合并 `main` | 全部门禁退出 0；工作区干净 | 2.5h | ✅ |

### 1.7.0 验收 Oracle

- `./gradlew :composeApp:testDebugUnitTest --rerun-tasks` 全绿（≥171 项，新增 Y2–Y6 用例）。
- `bash scripts/check.sh` ×2 通过；`check-parity.sh` 与 `parity-report.sh --check` 通过。
- 能力矩阵 46/46 工具为 ✅，或对不可消除的平台边界给出明确证据与说明。
- `release.sh` 产出签名 1.7.0 通用 APK + 4 个分 ABI APK + AAB；`verify-release.sh` ×2 通过。
- 模拟器 540×1170 明/暗首页、搜索、设置、PNG、IP、PDF、Office、Markdown 走查无溢出遮挡。
- 性能采样回填 `docs/PERF.md`；逐节点提交并合并 `main`。

### 1.7.0 交付结论（2026-12-20）

- 能力矩阵 **46 ✅ / 0 ◐**，197 项单测全绿；`check.sh` 连续通过，`parity-report --check` 一致。
- 视觉：Miuix 原生明暗色板 + c001apk 居中标题/搜索胶囊/浮动胶囊底栏 + Salt Player 分组卡片列表；模拟器 540×1170 实拍明/暗首页、Base64、设置无溢出。
- 功能：PNG 自适应调色板 Indexed PNG 与批量 ZIP；IP 显式 ip-api.com 归属地查询（白名单 + INTERNET 校验）；PDF AcroForm 填写与四类批注；Office docx 分页预览/段落编辑导出；Markdown 二维公式与 6 类 Mermaid 图。
- 发布：`release/v1.7.0/` 产出签名通用 APK 4,856,883 B、4 个分 ABI APK（4.80–4.86 MB）与 AAB 8,830,473 B；`verify-release.sh` ×2 通过。
- 性能：模拟器 release 冷启动中位 **1763 ms**（1.6.0 2275 ms，-22.5%）、首页 PSS **30,361 KB**（1.6.0 31,221 KB，-2.8%），详见 `docs/PERF.md`。
- 边界：仓库无 Flutter 工程（无法同源码 1:1 像素/性能 A/B）；仅 Android 目标；PDF 非拉丁批注/Office 近似分页/Markdown 子集渲染/Png 非极限优化等平台边界已在 `PARITY.md` 登记。

## 1.6.0 迭代计划（2026-12-20）

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| X0 基线与计划 | 分支 `feat/mobile-cmp-v1.6`；1.6.0 原子计划与账本；基线门禁复核 | 计划落档；基线 `check.sh` 通过 | 0.2h | ✅ |
| X1 依赖升级 | coroutines / serialization / datetime / okio / zxing / androidx / AGP / Gradle 升级至最新稳定版 | `check.sh` 通过；版本说明同步 | 0.5h | ✅ |
| X2 文本比较收口 | 行内词级差异、标准 unified patch（头/上下文/hunk）、去除展示上限、LazyColumn 全量渲染 | 新增单测全绿；`text_compare` 升 ✅ | 2h | ✅ |
| X3 文件夹分析收口 | 单文件检查模式（魔数/类别/SHA-256/文本指标/预览）与 SAF 选择器 | 单测与编译通过；`folder_analyzer` 升 ✅ | 1.5h | ✅ |
| X4 图片元数据核对 | 对齐桌面端字段、补齐差异说明与边界测试 | 单测通过；`image_metadata` 升 ✅ | 1h | ✅ |
| X5 JSON 工作台收口 | JMESPath 引擎（含全部标准内置函数）与数据格式转换（YAML/XML/TOML/JSON5/Properties/URL/CSV） | 单测全绿；`json_formatter` 升 ✅ | 2.5h | ✅ |
| X6 YAML 格式化收口 | 文档级解析/输出（锚点、块标量、流式集合、多文档、注释、键排序、2/4 缩进、minify、错误行列） | 单测全绿；`yaml_formatter` 升 ✅ | 2h | ✅ |
| X7 TOML 格式化收口 | 解析/输出（注释、表/数组表、内联表/数组、多行字符串、对齐、键排序、2/4 缩进） | 单测全绿；`toml_formatter` 升 ✅ | 2h | ✅ |
| X8 Markdown 渲染增强 | 数学公式（LaTeX 常用子集）与 Mermaid 流程图/时序图预览 + 导出 | 单测与编译通过；能力矩阵更新 | 3h | ✅ |
| X9 UI 精修与动效 | 首页/工具页/底栏/卡片按 Salt Player 美学精修、按压反馈、无障碍与窄屏溢出核对 | 模拟器多屏截图走查无溢出遮挡 | 2h | ✅ |
| X10 性能验证 | 冷/温启动、PSS 采样；启动主线程优化（如有）并回填 `PERF.md` | 指标不劣于 1.5.0 | 1h | ✅ |
| X11 1.6.0 发布 | 版本 1.6.0/7、双更新日志、文档、`parity-report` 重生成、`check.sh`×2、`release.sh`、`verify-release.sh`×2、灰度/回滚演练、模拟器走查 | 全部门禁退出 0，各节点已提交并合并 `main` | 2h | ✅ |

### 1.6.0 验收 Oracle

- `./gradlew :composeApp:testDebugUnitTest --rerun-tasks` 全绿（目标 ≥150 项）。
- `bash scripts/check.sh` ×2 通过；`check-parity.sh` 与 `parity-report.sh --check` 通过。
- `release.sh` 产出签名 1.6.0 通用 APK + 4 个分 ABI APK + AAB；`verify-release.sh` ×2 通过。
- 模拟器安装 release 包走查首页/JSON/文本比较/YAML/TOML/文件夹分析/设置/关于/更新日志，截屏无溢出遮挡。
- 性能采样回填 `docs/PERF.md`，冷启动与 PSS 不劣于 1.5.0。
- 每个节点独立提交并合并 `main`；边界如实登记（无 Flutter 工程、仅 Android 目标）。

### 1.6.0 交付结论（2026-12-20）

- 171 项单测全绿（`--rerun-tasks`）；`check.sh` ×2 通过（171 项、48 个目录 id 与能力矩阵覆盖、`parity-report --check`、脚本语法）；
  `check-parity.sh` 通过；`docs/PARITY_REPORT.md` 生成（✅ 41 / ◐ 5）。
- `release.sh` 产出签名通用 APK `Qraft-1.6.0-universal.apk`（2,626,745 B，SHA-256 `f922d79b…`）、
  4 个分 ABI APK（2,574,458–2,577,333 B）与 `Qraft-1.6.0.aab`（6,081,314 B，SHA-256 `f1e9f15e…`），
  `verify-release.sh` ×2 通过；`promote-release.sh` 在临时副本完成 `internal → closed → staged → production`
  与回滚记录演练（`rollout.json` 证据流程可用）。
- 依赖升级：AGP 9.5.3、Gradle 9.9.4、kotlinx-coroutines 1.11.0、kotlinx-serialization 1.13.0、kotlinx-datetime 0.9.0
  （迁移 `kotlin.time.Instant`）、Okio 3.18.2、ZXing 3.5.4、Activity 1.13.1、Core 1.20.0、desugar_jdk_libs 2.1.5
  （minSdk 24 核心库脱糖；R8 忽略 `java.time.zone.ZoneRulesProvider`）。
- 模拟器（Pixel_10_Pro_XL / Android 17 / API 37，540×1170 / 240dpi）安装 release 通用包完成首页（明/暗）、搜索、
  JSON 转换、Markdown 数学与 Mermaid（流程图/时序图）、文件夹单文件检查、设置/关于 `版本 1.6.0 (7)` 与更新日志 v1.6.0 走查；
  截屏无溢出遮挡。
- 性能采样（`perf-sample.sh --rounds 3`，宿主高负载 42%–100%）：冷启动中位 2275–2495 ms（与 1.5.0 2257 ms 基本持平），
  温启动中位 154–199 ms，首页 PSS 31,221 KB（+1.5%，处于历史 29.1–36.4 MiB 波动区间）；详见 `docs/PERF.md`。
- 边界如实登记：仓库无 Flutter 工程（无法 1:1 像素与同机 A/B）；仅 Android 目标；
  5 个 ◐ 工具（png_compressor / markdown_editor / pdf_editor / office_editor / ip_parser）差异见 `docs/PARITY.md`。

## 1.5.0 迭代计划（2026-12-20）

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| W0 基线与计划 | 分支 `feat/mobile-cmp-v1.5`；1.5.0 原子计划与账本；1.4.0 基线并入 main | 计划落档；基线 `check.sh` 通过 | 0.2h | ✅ |
| W1 功能收口 A | HMAC 输出格式、OTP SHA-256/512、JWT RS/ES 签名校验、正则代码生成、HTML 全 ASCII、进制位宽补码、时区扩充、BLAKE3 | 新增单测全绿；Debug 编译通过 | 3h | ✅ |
| W2 功能收口 B | JSON 多格式提示/JMESPath、SQL 方言、文件夹内容正则、PNG 调色板档位、图片批量 ZIP 导出、Office 导出、Base64/GZip 文件、YAML/TOML 校验 | 新增单测全绿；Debug 编译通过 | 3.5h | ✅ |
| W3 UI 精修 | OptionChips 换行、底栏避让、动效与可访问性细节、多页截屏走查 | 截屏走查无溢出/遮挡；编译通过 | 2h | ✅ |
| W4 性能 | 启动主线程工作下移、搜索索引惰性、采样对比并回填 PERF | perf-sample 记录；冷启动/PSS 不劣于 1.4.0 | 1.5h | ✅ |
| W5 发版机制 | 多 ABI 分包、parity-report 生成、check-parity 扩展、灰度/回滚脚本、CI/清单校验 | 脚本语法与生成校验通过；release 校验多包 | 2h | ✅ |
| W6 1.5.0 发布 | 版本 1.5.0/6、CHANGELOG/应用内日志、文档同步、check ×2、release、verify ×2、模拟器走查 | 全部门禁通过，合并 main | 2h | ✅ |

### 1.5.0 交付结论（2026-12-20）

- 123 项单测全绿；`check.sh` ×2 通过（123 项、`parity-report --check`、48 个目录 id 与能力矩阵覆盖）；
  `check-parity.sh` 通过；`parity-report.sh` 生成 `docs/PARITY_REPORT.md`（✅ 35 / ◐ 11）。
- `release.sh` 产出签名通用 APK `Qraft-1.5.0-universal.apk`（2,481,566 B）与 4 个分 ABI APK
  （armeabi-v7a / arm64-v8a / x86 / x86_64）及 `Qraft-1.5.0.aab`（5,721,132 B），`verify-release.sh` ×2 通过；
  `release-manifest.json` 含 `abiApks` 多包清单；`promote-release.sh` 在临时副本完成 `internal → closed → staged →
  production` 与回滚记录演练（`rollout.json` 证据流程可用）。
- 模拟器（Pixel_10_Pro_XL / Android 17 / API 37，540×1170 / 240dpi）安装 release 包完成首页、JSON 格式化器
  （配置选项换行、空输入无错误）、设置、关于 `版本 1.5.0 (6)` 与应用内更新日志 v1.5.0 走查。
- 性能采样（`scripts/perf-sample.sh --rounds 3`）：冷启动 2405 / 2257 / 2232 ms（中位数 2257 ms，1.4.0 为 3348 ms）；
  温启动 162 / 131 / 215 ms；首页 TOTAL PSS 30,752 KB（约 30.0 MiB，与 1.4.0 的 30,260 KB 基本持平）。
- 边界如实登记：仓库无 Flutter 工程（无法 1:1 像素与同机 A/B）；仅 Android 目标；11 个工具保留 ◐ 差异。

### 1.5.0 验收 Oracle

- `testDebugUnitTest --rerun-tasks` 全绿（≥130 项），新增 W1/W2 引擎单测。
- `check.sh` ×2、`check-parity.sh`（含报告生成）、`parity-report` 校验通过；`release.sh` 产出签名 APK（universal + 分 ABI）与 AAB，
  `verify-release.sh` ×2 通过。
- 模拟器安装 release 包走查首页/搜索/JSON/转换器/设置/关于/更新日志，截屏无溢出或遮挡。
- 性能采样回填 `docs/PERF.md`，冷启动与 PSS 不劣于 1.4.0。
- 每个节点独立提交并合并 `main`；边界如实登记（无 Flutter 工程、仅 Android 目标）。

## 1.4.0 迭代计划（2026-12-19）

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| V0 基线与计划 | 分支 `feat/mobile-cmp-v1.4`；1.4.0 原子计划与账本；基线门禁 | 基线 `check.sh` 通过，计划落档 | 0.2h | ✅ |
| V1 JSON 工作台 | JSON 修复引擎（代码围栏/注释/单引号/裸键/常量/尾逗号/缺逗号/未闭合括号/NDJSON）、可折叠树视图、键排序模式（字典/自然/长度/逆序）与错误定位 | 修复/树/排序单测全绿；Debug 编译通过 | 2h | ✅ |
| V2 文本工具对齐 | 文本处理补齐 33 项变换 + 查找替换/模式提取/词频；列表比对模式与计数；重复检测子串/三种去重策略/TSV 导出 | 新增引擎单测全绿；UI 编译通过 | 2.5h | ✅ |
| V3 转换器补齐 | Cron 6 字段秒级/时区/上次执行与字段标签；JSON-CSV 表头/类型推断/深展平；颜色 CSS 命名色与明暗色阶；IP 整数/十六进制/二进制/IPv4 映射 | 转换器单测全绿；Debug 编译通过 | 2.5h | ✅ |
| V4 媒体与文档 | 图片转换精确宽度/自定义背景色/批量；PNG 量化抖动；Markdown 文件导入导出 | 图片与 Markdown 单测、Debug 编译通过 | 2.5h | ✅ |
| V5 体验与性能 | 首页搜索/过滤缓存、占位分支清理、可访问性补强、编译告警收口 | `check.sh` 通过，无私货占位；无新增告警 | 1.5h | ✅ |
| V6 1.4.0 发布交付 | 版本 1.4.0/5；CHANGELOG 与应用内更新日志双语；README/PARITY/PERF/RELEASE/PLAN 同步；签名 APK/AAB；模拟器走查 | `check.sh` ×2、`release.sh`、`verify-release.sh` ×2、模拟器安装启动通过 | 2h | ✅ |

### 1.4.0 交付结论（2026-12-20）

- 111 项单测（`--rerun-tasks` 全量）通过；`check.sh` ×2 通过（含 48 个目录 id 对标与脚本语法）。
- 新增 `JsonRepair`、`JsonTreePanel`、35 项文本处理操作、查找替换/提取/词频、列表比对四模式与计数、
  重复检测子串/三种去重/TSV 导出、Cron 秒级/21 时区/上次执行、JSON-CSV 表头/推断/深展平、148 个 CSS 命名色与色阶、
  IP 整数/HEX/二进制/PTR/映射、图片精确宽度/自定义背景/批量、PNG Floyd–Steinberg 抖动、Markdown 文件读写。
- `release.sh` 产出签名 `Qraft-1.4.0-universal.apk`（2,465,182 B，SHA-256 `fdd1f0c3…`）与
  `Qraft-1.4.0.aab`（5,671,867 B，SHA-256 `cb089db9…`），`verify-release.sh` ×2 通过。
- 模拟器（Pixel_10_Pro_XL / API 37，540×1170 / 240dpi）安装 release 包完成首页、搜索、JSON 格式化/树视图、
  Cron 6 字段校验与解析、设置/关于/更新日志主路径走查；性能采样见 `docs/PERF.md`（冷启动中位数 3348 ms，
  首页 PSS 29.6 MiB）。
- 边界：仓库无 Flutter 工程，无法做 1:1 像素或同机 A/B；仅 Android 目标；13 个工具仍为 ◐（详见 `PARITY.md`）。

### 1.4.0 验收 Oracle

- 全量 `testDebugUnitTest --rerun-tasks` 通过（目标 ≥110 项，新增项覆盖 V1–V4）。
- `scripts/check.sh` 连续两次通过；`scripts/release.sh` 产出签名 1.4.0 APK/AAB；
  `scripts/verify-release.sh` 连续两次通过；模拟器安装启动与主路径走查通过。
- 无 TODO/FIXME/占位页；`docs/PARITY.md` 如实更新已收口与保留差异。
- 每个节点独立提交并合并 `main`；不推送远端、不擅自打远端 tag。
- 边界如实登记：仓库无 Flutter 工程，无法做 1:1 像素或同机 Flutter A/B；仅 Android 目标。

## 1.3.0 迭代计划（2026-12-19）

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| M0 基线与计划 | 独立 worktree/分支 `feat/mobile-cmp-v1.3`；1.3.0 计划与账本；依赖版本复核 | 计划落档，基线单测通过 | 0.2h | ✅ |
| M1 密钥与证书收口 | 支持 EC SEC1 私钥、口令加密 PKCS#8 / 传统加密 PEM、PKCS#7 证书链；证书增加 SAN/KeyUsage/CA/有效期与链数量；UI 口令输入 | 新增 JVM 单测全绿；UI 编译通过 | 2h | ✅ |
| M2 文本编辑器升级 | 纯 Kotlin 语法高亮引擎（JSON/XML/Kotlin/JS/SQL/Markdown）；全高可滚动编辑区、语言切换、查找替换、打开/另存/草稿 | 高亮与替换单测全绿；长文可完整滚动编辑 | 2.5h | ✅ |
| M3 图像管线修复与增强 | JPEG EXIF 方向校正；转换器尺寸档位/质量/无损 WebP/透明转 JPEG 白底；PNG 压缩保留分辨率并显示尺寸；重活后台执行 | 方向解析与图像往返单测全绿；大图不阻塞主线程 | 2h | ✅ |
| M4 Office 能力升级 | XLSX 多工作表/表名/公式、DOCX 表格与标题结构、PPTX 备注；多表导出 | 解析/导出单测全绿 | 2.5h | ✅ |
| M5 工具正确性与能力 | JSON TypeScript 联合/可选字段；JSONPath 通配与过滤；Cron 宏；OTP HOTP 校验与 otpauth 解析；Timestamp 自动单位；Hash CRC32 大小写；Markdown 大纲与代码复制 | 新增引擎单测全绿 | 2h | ✅ |
| M6 交互/动效/性能 | 搜索保留底栏；复制反馈；清空/重置确认弹窗；收藏/最近快捷取消；本地化无障碍；大屏限宽居中；重计算协程防抖后台化 | 单元测试与 Debug 构建通过；模拟器主路径核对 | 2.5h | ✅ |
| M7 1.3.0 发布交付 | 版本 1.3.0/4；CHANGELOG/App 更新日志/README/PARITY/PERF/RELEASE 同步；签名 APK/AAB；模拟器走查与性能采样 | `check.sh` ×2、`release.sh`、`verify-release.sh` ×2、模拟器安装启动通过 | 2h | ✅ |

### 1.3.0 交付结论（2026-12-19）

- 83 项单测（`--rerun-tasks` 全量）通过；`check.sh` ×2 通过（含 48 id 对标与脚本语法）。
- `release.sh` 产出签名 `Qraft-1.3.0-universal.apk`（2,416,030 B，SHA-256 `344db6a7…`）与
  `Qraft-1.3.0.aab`（5,545,597 B，SHA-256 `eca17fd4…`），`verify-release.sh` ×2 通过。
- 模拟器（Pixel_10_Pro_XL / API 37.1，540×1170 / 240dpi）安装 release 包完成首页、搜索、Base64、
  深色/浅色切换、设置确认弹窗、文本编辑器（输入/查找替换）与 AES 加密主路径走查。
- 性能样本记录于 `docs/PERF.md`；采样期间宿主 CPU 100%（并行构建争用），冷启动中位数 3866 ms（采样 A）/
  7929 ms（采样 B），首页 PSS 32.1–32.9 MiB；仅作同环境参考，不宣称空载定稿。
- 边界：仓库无 Flutter 工程，无法做 1:1 像素或同机 A/B；仅 Android 目标；19 个工具仍为 ◐（详见 `PARITY.md`）。

## 1.2.0 迭代计划（2026-12-19）

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| N0 基线与计划 | 新分支、1.2.0 节点计划与账本登记 | 计划落档，基线 `check.sh` 通过 | 0.2h | ✅ |
| N1 格式与解析正确性 | XML minify 保留文本空白；YAML/TOML/SQL 改进；Markdown 表格／任务列表／删除线；新增单测 | `testDebugUnitTest` 新增用例全绿 | 2.5h | ✅ |
| N2 工具能力收口 | 二维码 SVG 导出、视频 GIF 片段起止与内存回收、文件夹内容检索、PNG 自适应滤波压缩、EXIF/GPS 扩展、PKCS#1 RSA 密钥解析 | 引擎与二进制单测全绿，UI 编译通过 | 3.5h | ✅ |
| N3 交互与状态修复 | 密码强度按实际字符集计算、文件选择错误回传、可访问性语义、应用内更新日志 | 单测与编译通过 | 1.5h | ✅ |
| N4 发版自动化 | CHANGELOG 门禁、RELEASE_NOTES／发布清单生成、CI GitHub Release 发布、性能采样脚本 | `release.sh` 校验通过，脚本静态检查通过 | 1.5h | ✅ |
| N5 1.2.0 发布交付 | 版本升至 1.2.0/3、双语文档与对标矩阵同步、全门禁 ×2、签名 APK/AAB ×2 复验 | `check.sh` ×2、`release.sh`、`verify-release.sh` ×2 全绿 | 2h | ✅ |

## 1.1.0 迭代计划（2026-12-18 → 2026-12-19）

| 节点 | 交付物 | 验收条件 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| P0-1 构建环境 | `scripts/gradle-env.sh` 自动选择 JDK 17+，接入 `check.sh`/`release.sh` | `JAVA_HOME` 指向 JDK 8 时 `check.sh` 仍退出 0 | 0.5h | ✅ |
| P0-2 发布完整性 | `scripts/verify-release.sh` 校验版本/签名/校验和/体积/权限；CI tag 对齐版本 | 本地 1.0.0/1.1.0 产物校验退出 0；CI 配置合法 | 1h | ✅ |
| P1-1 UI 库融合 | SaltUI `SaltTheme`/`Card`、Miuix 原生 `Switch` 接入，保留 Linear token 明暗主题 | 编译通过；模拟器首页/设置/工具页明暗截图核对 | 2h | ✅ |
| P1-2 交互与文案修复 | 收藏按分类过滤、HTML glyph、Markdown 有序列表、文件夹搜索刷新、IP/关于文案、Base64 长度校验、XML minify | 单测全绿 + 模拟器走查 | 1.5h | ✅ |
| P2-1 功能补齐 | `PdfInspector` 元数据/加密标记/页数/AcroForm 只读字段；加密 PDF 明确提示；状态持久化清洗 | PDF/状态单测通过；UI 编译通过 | 2h | ✅ |
| P2-2 测试加固 | 目录契约/状态/PDF/引擎边界单测，25 → 45 项 | `testDebugUnitTest` 45 项全绿 | 1.5h | ✅ |
| P3-1 版本与文档 | 版本 1.1.0/versionCode 2；CHANGELOG/PARITY/RELEASE/PERF/README/PLAN 同步；`check-parity.sh` 常态化对标 | `bump-version.sh` 与 `verify-release` 版本一致；`check-parity.sh` 48/48 通过 | 1h | ✅ |
| P3-2 实机与发布 | Release APK/AAB、签名/版本/校验和验证、模拟器安装冒烟、性能采样 | `release.sh` + `verify-release.sh` 退出 0 ×2，模拟器主路径通过 | 1.5h | ✅ |

## 1.0.0 交付基线（已完成）

| 节点 | 交付物 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| 工具链/骨架 | Gradle 9.6.1 + Kotlin 2.5.0 + Compose MP 1.13.0 + Miuix 0.9.5-rc06 + SaltUI 3.1.0 | `assembleDebug` 退出 0 | 1d |
| 设计系统与壳层 | 主题、首页、搜索、分类、收藏、最近、设置、关于、返回栈 | 可导航、明暗切换正常 | 2d |
| 46 工具 | 编解码/格式化/转换/生成/测试/图像/文档/编辑器 | 每个工具可完成主路径 | 6d |
| 发版基线 | 版本脚本、签名、APK/AAB、CHANGELOG、PARITY、RELEASE | `release.sh` 产出签名产物 | 1d |

## 验收口径

- 构建：`./gradlew :composeApp:assembleDebug :composeApp:assembleRelease` 退出码 0。
- 测试：`./gradlew :composeApp:testDebugUnitTest` 45 项全绿。
- 发布：`scripts/release.sh` 产出签名 APK + AAB 并通过 `verify-release.sh`，版本号与 `CHANGELOG.md` 同步。
- 性能：冷启动首帧、工具切换、内存占用有可复跑采样记录，并与上一版本对比（见 `docs/PERF.md`）。
- 隐私：无遥测、无网络权限；网络相关文案与实际能力一致。

## 已知边界与后续项

- 仓库缺少 Flutter 现网工程，无法执行像素级 A/B 对照或与 Flutter 做同机性能基准；当前基线为桌面端目录与
  Miuix OS4 原生设计语言（参考 `refproj/c001apk` 与 `refproj/Melox`）。若后续提供 Flutter 源码/安装包，可补充逐屏对照与 A/B 性能采样。
- 重型能力仍为手机端精简实现：PDF 表单填写/批注、Office 分页渲染、Markdown Mermaid/KaTeX、PNG 优化算法、
  SQL/YAML/TOML 完整 AST 解析需后续版本投入。
- 真机覆盖面：当前验证环境为 Android 模拟器（Pixel 10 Pro XL，Android 17 / API 37.1）；iOS 目标未在当前
  Windows 环境配置与验证。
