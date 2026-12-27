# Changelog — Qraft Mobile

遵循 Keep a Changelog，版本号与 `version.properties` 同步。

## [1.11.0] - 2026-12-27

在 1.10.0 基础上完成运行时性能、功能覆盖与 UI 表现力三项专项，并完成 1.11.0 版本收口。

### Added

- 证书解码：新增扩展用途 EKU（serverAuth/clientAuth/codeSigning 等）、SKI、AKI，以及完整 ASN.1 结构展开查看与复制。
- 公钥解析：新增 RSA 模数（hex）/公钥指数、EC 曲线名与公钥点 hex、Ed25519/Ed448 公钥 hex。
- 文件流程：GZip 支持选择文件压缩并保存 `.gz`、读取原始 `.gz` 或 Base64 文本自动解压/预览/另存，新增魔数识别与保存名推导；Base64 解码方向支持选择 ≤12 MiB 文件。
- 颜色工具：新增 WCAG 相对亮度、对比度与 AA/AAA 普通/大字分级，颜色页展示白底/黑底对比结果。
- UI 表现力：页面转场按前进/返回方向滑入退回；首页工具行按压缩放、筛选 chip 选中弹簧放大、搜索胶囊聚焦描边宽度联动、分组色条颜色过渡与分类图标渐变描边；复制/清空/芯片反馈动效；统计数字滚动；主题预览卡缩放描边；底栏宽度弹簧。

### Changed

- 大数进制：`NumberBaseConverter` 改用平台 `BigInteger`，100k 位二进制转十进制本机基准 69ms 且可往返（旧实现 50k 位 3,305ms）。
- 热路径：Base64 解码两趟索引扫描避免中间字符串；`urlEncodeUri` 按 UTF-8 字节单趟编码（修正代理对）；`textStats` 单趟统计并移除每次调用的 Regex 编译；`detectLanguage` 仅采样前 4K 字符；`findReplace` 缓存最近正则。
- 主线程响应：Base64/GZip/HTML/JWT/HMAC/证书/公钥/进制转换/JSON 树与格式嗅探/JSON 数组表格与编辑器查找计数改走后台防抖；PDFBox 资源改为首次使用 PDF 时懒初始化。
- 版本升至 1.11.0 / 13；单测 235 → 243；能力矩阵保持 46 ✅ / 0 ◐。

### Known limitations

- 仓库内无 Flutter 工程，无法执行同一源码 1:1 像素或同机 Flutter 性能 A/B。
- 本轮无连接的模拟器/真机，未重做设备走查与冷启动/PSS 采样；仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）。

## [1.10.0] - 2026-12-27

在 1.9.0 基础上完成运行时性能、UI 表现力与功能覆盖三项收口，并升级依赖、完成 1.10.0 签名发版。

### Added

- 哈希与认证：新增 BLAKE3 摘要（与官方测试向量对齐），JWT 新增 EdDSA（Ed25519 / Ed448）签名与校验。
- 文件能力：哈希工具支持选择文件（≤32 MiB）计算 MD5 / SHA-1 / SHA-256 / SHA-384 / SHA-512 / BLAKE3 / CRC32；Base64 支持从文件编码（≤8 MiB）与解码结果另存为二进制文件。
- HTML 编解码器命名实体表扩展至约 190 个（Latin-1、货币/排版、箭头、数学符号、希腊字母），未知实体保持原样。
- 8 个工具分类新增明暗两套识别色（Glyph、筛选 chip、分组色条与工具页头部统一读取并平滑过渡）。
- 交互表现力：`qraftPressScale` 弹簧按压缩放接入图标/复制/芯片/筛选控件；首页收藏、搜索结果与分组卡片接入 `animateItem` 进出位移动效；搜索胶囊聚焦时淡主色底与主色描边。

### Changed

- 差异引擎：`DiffEngine` 改为线性空间 Myers（显式栈 + 中段搜索深度上限），移除 O(n×m) DP 表与词级差异 250k DP 上限；20k 行重排可保留 19,500 行相同并快速完成。
- 编辑器与渲染：语法高亮移至后台线程 16ms 防抖计算，计算期间显示纯文本；`JsonTools.format` 复用预置 `Json` 实例；搜索命中高亮并缓存编辑器与 Markdown 预览渲染结果。
- 热路径优化：消除引擎热路径重复正则编译，优化差异、编解码与 Markdown/Mermaid/SyntaxHighlighter 路径。
- 外观默认值：默认开启 OS4 栏背景模糊并对齐顶栏渐变遮罩。
- 依赖升级：Okio 3.18.2 → 3.19.0、kotlinx-datetime 0.9.0 → 0.9.1（其余保持最新稳定/候选版）。
- 版本升至 1.10.0，versionCode 12；单测 207 → 235 项；能力矩阵保持 46 ✅ / 0 ◐。

### Known limitations

- 仓库内无 Flutter 工程，无法执行同一源码 1:1 像素或同机 Flutter 性能 A/B。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）。
- 平台边界与 1.9.x 相同：PDF 批注 Helvetica、Office 近似分页、Markdown 子集渲染、PNG 非极限压缩、栏模糊需 Android 13+。

## [1.9.0] - 2026-12-21

在 1.8.1 基础上把外观设置中的触感与预测返回真正接入运行时，补齐英文界面错误本地化与归属地语言参数，并强化发布网络白名单校验。

### Added

- 配置化触感：通过 `LocalHapticFeedback` 向全部 Miuix 控件注入统一实现，覆盖开关、自定义点击、工具栏按钮、弹窗按钮、列表项与工具动作；支持关闭、系统默认、自定义强度与反向效果，API < 26 自动回退系统反馈。
- 预测返回：`predictiveBack` 开关接入 `PredictiveBackHandler`，手势进度驱动当前页位移/缩放/透明度，取消时复位；关闭时沿用传统 `BackHandler`。
- 英文错误本地化：`localizeError` 覆盖全部固定引擎错误与动态模板，`ErrorCard` 与 Markdown 打开错误接入；新增源码级单测扫描引擎错误确保均有英文映射。
- IP 归属地查询按界面语言传递 `lang=zh-CN` / `lang=en`。
- `verify-release.sh` 新增源码网络白名单校验：仅允许 `ip-api.com` 明文域且 `base-config` 禁止明文。

### Changed

- 版本升至 1.9.0，versionCode 11；单测 201 → 207 项；能力矩阵保持 46 ✅ / 0 ◐。
- README、能力矩阵、发布流程、性能采样与对标报告同步到 1.9.0。

### Fixed

- 修复设置页「预测返回手势」仅持久化、未影响返回处理的问题。
- 修复关闭触感/自定义触感设置未覆盖 Miuix 控件与自定义点击的问题。
- 修复英文界面下引擎错误与工具兜底错误仍显示中文的问题。

### Known limitations

- 仓库内无 Flutter 工程，无法执行同一源码 1:1 像素或同机 Flutter 性能 A/B。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）。
- 平台边界与 1.8.x 相同：PDF 批注 Helvetica、Office 近似分页、Markdown 子集渲染、PNG 非极限压缩、栏模糊需 Android 13+。

## [1.8.1] - 2026-12-21

1.8.0 的质量加固版本：修复 Android Lint 阻断，收紧纯 Miuix 与发布门禁，并补齐 Android 13 单色启动图标。

### Fixed

- 修复 `windowLightNavigationBar` 在 minSdk 24 下缺少 API 27 保护导致的 Android Lint `NewApi` 阻断错误；为 `enableOnBackInvokedCallback` 补齐 API 33 属性标注。
- 补齐自适应启动图标的 `monochrome` 层，支持 Android 13+ 主题化图标。

### Changed

- `scripts/check.sh` 与 `scripts/release.sh` 纳入 `:composeApp:lintDebug`；纯 Miuix 源码扫描扩展至 `BasicText`/`BasicTextField`、`AndroidView`/`viewinterop` 与 `android.widget` 原生控件，Gradle 声明扫描同时覆盖 `libs.versions.toml`。
- CI 发布任务结束后以 `if: always()` 清理临时解码的 keystore 与口令配置文件，避免签名材料残留。
- 版本升至 1.8.1，versionCode 10；单测保持 201 项全绿；能力矩阵保持 46 ✅ / 0 ◐。

## [1.8.0] - 2026-12-21

在 1.7.0 基础上完成 Miuix OS4 全页面迁移与纯 Miuix 单栈收口：移除 SaltUI，接入 blur / glass / material / preference 模块，补齐主题设置页、OS4 玻璃顶/底栏与横向分页主页签；全部输入控件迁至 Miuix `TextField`，并强化源码级 UI 约束门禁。单元测试 198 → 201 项。

### Added

- Miuix OS4 壳层：`QraftScaffold` 页面级背景记录与 Android 13+ 渐变/整体模糊顶底栏（低版本与无着色器时降级纯色）、玻璃圆形工具栏按钮、`GlassNavigationBar` 浮动胶囊底栏、四个主页签 `HorizontalPager` 左右滑动。
- 主题设置页：明暗预览卡、跟随系统、系统主题色（Material You）、20 种主题色与自定义 6 位种子色、9 种调色风格、纯黑背景、压暗图片、顶/底栏样式、栏背景模糊、字体/内容缩放滑块、预测返回、触感反馈/自定义触感/强度/兼容模式。
- 外观设置持久化：沿用 `settings.*` 键并兼容旧 `settings.dynamicColor`；非法枚举、越界索引与 `NaN`/`Infinity` 缩放回退安全默认值。
- 全部 UI 图标改用 Miuix 原生符号（`miuix-icons-symbol`），新增 `miuix-blur` / `miuix-glass` / `miuix-material` / `miuix-preference` 依赖。
- 常态化门禁新增源码扫描：`Material`、`SaltUI`、原生 `BasicTextField` 零命中，Gradle UI 依赖白名单仅 `top.yukonga.miuix.kmp`。

### Changed

- 移除 SaltUI 依赖与主题适配；首页搜索、工具 `CodeArea` 与语法高亮编辑器全部改用 Miuix `TextField`，保留等宽字体、选区/组合输入与语法高亮。
- 详情页系统栏 inset 统一由 `QraftScaffold` 处理，移除 `App.kt` 重复的底部/横向系统栏 padding。
- 自定义主题色仅在确认 6 位十六进制值后生效，取消对话框不再误切到「自定义」；明暗预览标签随界面语言切换。
- 版本升至 1.8.0，versionCode 9；单测 198 → 201 项（新增设置边界、旧键兼容与外观枚举持久化用例）；能力矩阵保持 46 ✅ / 0 ◐。

### Fixed

- 修复 Miuix 搜索框在快速连续输入时因外部状态回写竞态丢字符的问题，改为受控 `TextField` 同步。
- 修复字体/内容缩放持久化读取 `NaN` 时未回退默认值的问题。
- 修复从主题颜色下拉选择「自定义」后取消仍改变当前主题的问题。

### Known limitations

- 仓库内无 Flutter 工程，无法执行同一源码 1:1 像素或同机 Flutter 性能 A/B。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）。
- 平台边界：PDF 批注文本使用 Helvetica（非拉丁字符跳过并提示）；Office 分页为近似排版；Markdown 公式/Mermaid 为常用子集原生渲染；PNG 非 OxiPNG/zopfli 极限体积；栏背景模糊需 Android 13+ 与运行时着色器。

## [1.7.0] - 2026-12-20

在 1.6.0 基础上完成 c001apk/Miuix 原生视觉 1:1 迁移并收口最后 5 个 ◐ 工具（PNG 调色板、IP 归属地、PDF 表单/批注、Office docx 编辑分页、Markdown 二维公式与六类 Mermaid 图表），能力矩阵达到 46 ✅ / 0 ◐，单元测试 171 → 197 项。

### Added

- 视觉体系：主题切换为 Miuix 原生明暗色板（暗底 `#101010`、浅色 `#F7F7F7`、`surfaceContainer` 卡片），首页改为居中标题 + 46dp 搜索胶囊 + 胶囊分类 chips + Salt Player 分组卡片列表 + 浮动胶囊底栏；工具页与设置页分组卡片化。
- PNG 压缩器：自适应中位切分调色板（64/128/192/255 色）输出 Indexed PNG（PLTE/tRNS），可选 Floyd–Steinberg 抖动；1/2/4/6 无损档；批量多选压缩并导出 ZIP。
- IP 解析器：显式点击查询 ip-api.com 归属地/ISP/ASN/时区/坐标/网络特征/反向 DNS，支持本机公网 IP；仅 `network_security_config` 白名单域名可访问。
- PDF 编辑器：PDFBox-Android 实现 AcroForm 表单填写写回（文本/复选/单选/下拉/列表）与文本/便签/高亮/删除线批注叠加，另存副本，逐项容错。
- Office 工具：docx 分页纸张预览、点按段落编辑并写回 DOCX（保留段落/字体样式）；pptx/xlsx 既有能力保持。
- Markdown：块级公式二维排版（分式/根号/上下标/矩阵）与 Mermaid 饼图/状态图/类图/ER 图预览。
- 依赖：ZXing 3.5.4 → 3.6.0；新增 PDFBox-Android 2.0.27.0（非 UI 功能库，排除其旧版 BouncyCastle）。

### Changed

- 版本升至 1.7.0，versionCode 8；单测 171 → 197 项；能力矩阵 46 ✅ / 0 ◐。
- 隐私边界：默认零网络访问，仅 IP 归属地显式查询访问 `ip-api.com`；About/README/RELEASE 与发布权限校验同步。

### Known limitations

- 仓库内无 Flutter 工程，无法执行同一源码 1:1 像素或同机 Flutter 性能 A/B。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）。
- 平台边界：PDF 批注文本使用 Helvetica（非拉丁字符跳过并提示）；Office 分页为近似拍版；Markdown 公式/Mermaid 为常用子集原生渲染；PNG 非 OxiPNG/zopfli 极限体积。

## [1.6.0] - 2026-12-20

在 1.5.0 基础上完成剩余工具深度收口、Markdown 数学与图表预览、依赖升级与 UI/动效精修。单元测试 123 → 171 项。

### Added

- 文本比较：行内词级差异高亮（CJK 逐字/标点/空白分片）、标准 unified patch（`---`/`+++`、hunk 头、上下文）、仅显示变更行，`LazyColumn` 全量渲染去除 300 行截断。
- 文件夹分析器：新增单文件检查模式（扩展名分类、魔数嗅探、BOM/UTF-8/GBK 解码、行/词/字符、SHA-256、前 30 行预览）。
- 图片元数据：PNG `tEXt`/`zTXt`/`iTXt`/`pHYs`/`eXIf`、JPEG JFIF/COM/ExifSubIFD 与曝光/光圈/ISO/焦距/拍摄时间、WebP `EXIF`/`ANMF`/VP8/VP8L、GIF 色表/帧数/透明/隔行/循环/注释、BMP 压缩与方向。
- JSON 工作台：新增 JMESPath 查询引擎（投影/切片/过滤/管道/多选/比较/表达式引用与全部标准内置函数）；新增转换为 YAML/XML/TOML/JSON5/Properties/URL 参数/CSV。
- YAML 格式化：文档级解析/输出（2/4 缩进、递归键排序、注释/锚点/别名/标签/块标量/流式集合/多文档保留、单行 flow 压缩、错误行列定位）。
- TOML 格式化：文档级解析/输出（注释/空行/多行字符串/数组与内联表、2/4 缩进、等号对齐、键排序、单行压缩、错误行列定位）。
- Markdown：支持 `$...$`/`$$...$$` 数学公式（LaTeX 常用子集：分数/根号/上下标/矩阵/常用符号）与 Mermaid 流程图/时序图原生 Canvas 预览（节点形状/箭头/标签/参与者/消息/备注），HTML 导出保留 `math`/`mermaid` 占位。
- UI/动效：选项/分类芯片与底栏选中态颜色过渡动画、底栏柔和投影与近不透明表面、Mermaid 图表无障碍描述。
- 依赖升级：AGP 9.5.3、Gradle 9.9.4、kotlinx-coroutines 1.11.0、kotlinx-serialization 1.13.0、kotlinx-datetime 0.9.0（迁移 `kotlin.time.Instant`）、Okio 3.18.2、ZXing 3.5.4、AndroidX Activity 1.13.1 / Core 1.20.0、desugar_jdk_libs 2.1.5（minSdk 24 核心库脱糖）。

### Fixed

- 修复 YAML/TOML 规范化后末尾换行与块标量缩进语义、YAML 流式集合续行与根标量注释丢失问题。
- 修复图片元数据 JPEG marker 扫描、WebP/PNG EXIF 解析与损坏输入越界问题；扩展 GIF/WebP/BMP 字段与截断警告。
- 修复 JSON `sum()` 整数显示为小数、JMESPath 过滤/投影边界与格式转换细节。

### Changed

- 版本升至 1.6.0，versionCode 7；单测 123 → 171 项；`docs/PARITY.md` 能力矩阵 41 ✅ / 5 ◐（保留 png_compressor、markdown_editor、pdf_editor、office_editor、ip_parser 差异）。
- `README.md`、`docs/PARITY.md`、`docs/RELEASE.md`、`docs/PERF.md`、`docs/PLAN.md` 与对标报告同步至 1.6.0。

### Known limitations

- 仓库内无 Flutter 工程（无 `pubspec.yaml` / `*.dart`），无法执行 1:1 像素对照或同机 Flutter 性能 A/B。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）；iOS/桌面目标未在当前 Windows 环境构建。
- 保留的 5 个 ◐ 工具差异：PNG 压缩非 OxiPNG/pngquant 等价；Markdown 数学为 Unicode 线性排版、Mermaid 仅 flowchart/sequenceDiagram；PDF 无表单填写/批注；Office 无分页渲染/版式还原；IP 归属地查询因本地优先不联网。

## [1.5.0] - 2026-12-20

在 1.4.0 基础上收口剩余工具能力、精修 UI 与启动路径，并完善多 ABI 打包、常态化对标报告与灰度/回滚机制。单元测试 111 → 123 项。

### Added

- 加密与认证：HMAC 新增 Base64 / Base64URL 输出（Hex 支持大写）；OTP 支持 SHA-1/SHA-256/SHA-512（RFC 6238 向量验证）；JWT 新增 HS384/HS512 与 RS256/384/512、ES256/384/512（PEM 密钥解析、ECDSA DER↔R‖S 转换）。
- 正则测试：新增扩展模式 x（忽略字符类外空白与 `#` 注释）与 Kotlin / Java / JavaScript / Python 代码生成。
- 编码与转换：HTML 编码新增「非 ASCII 转十六进制实体」档位；进制转换新增 8/16/32/64 位补码；时间戳时区选项扩至 17 项。
- JSON / SQL：JSON 查询兼容省略 `$` 的 JMESPath 风格路径（如 `items[0].name`），并新增输入格式嗅探（JSON / NDJSON / XML / CSV / TSV / TOML / YAML 提示）；SQL 格式化新增标准 / MySQL / PostgreSQL 方言关键字集。
- 文件与图片：文件夹分析器内容检索支持正则（非法正则明确报错）；PNG 量化新增 256 色（3-3-2）与 64 色（2-2-2）调色板档位；图片批量转换新增 ZIP 打包导出。
- 发版与对标：新增 `scripts/parity-report.sh`（生成 `docs/PARITY_REPORT.md` 并接入 `check.sh` `--check`）、`scripts/promote-release.sh`（灰度/正式推进与回滚记录 `rollout.json`）；`release.sh` 产出通用 APK + 4 个分 ABI APK + AAB，`verify-release.sh` 校验多 ABI 原生库、签名、体积与清单；`perf-sample.sh` 增加温启动与冷启动中位数；CI 支持手动触发。

### Fixed

- 修复 JSON / XML / YAML / TOML / SQL 格式化器在空输入时展示错误提示的问题，空输入现在保持静默；JSON 配置区在窄屏下不再裁切隐藏选项。

### Changed

- UI：`OptionChips` 由横向裁切滚动改为 `FlowRow` 自动换行，窄屏下配置选项全部可见；工具搜索索引改为首次搜索时惰性构建，降低冷启动主线程开销。
- 版本升至 1.5.0，versionCode 6；单测 111 → 123 项；`docs/PARITY.md`、`docs/RELEASE.md`、`docs/PERF.md`、README 同步。

### Known limitations

- 仓库内无 Flutter 工程（无 `pubspec.yaml` / `*.dart`），无法进行 1:1 像素对照或同机 Flutter 性能 A/B；基线仍为桌面端目录与 Salt Player/SaltUI 设计语言。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）；iOS/桌面目标未在当前 Windows 环境构建。
- 保留的工具差异见 `docs/PARITY.md`（PDF 表单/批注、Office 分页版式、Markdown Mermaid/KaTeX、YAML/TOML 完整 AST、PNG 与 pngquant 等价度、IP 归属地等）。

## [1.4.0] - 2026-12-20

在 1.3.0 基础上继续对齐桌面端工具深度：补齐 JSON 修复与树视图、文本处理操作集、转换器选项、图片批量与 Markdown 文件流，并收口搜索性能与可访问性。单元测试 83 → 111 项。

### Added

- JSON 工作台：新增显式「修复 JSON」入口（Markdown 围栏、注释、单引号、裸键、Python/JS 常量、尾逗号、缺逗号/冒号、未闭合括号、尾随垃圾、NDJSON 与裸标量）、可折叠 JSON 树视图（展开/收起全部、数组/对象徽标、值类型着色、大文档截断提示）以及键排序模式（默认 / A→Z / 自然 / 长度 / 十六进制 / 逆序）；解析改为严格 JSON 语义。
- 文本处理：操作集扩展至 35 项（命名风格 camel/Pascal/snake/kebab/CONSTANT、自然排序、行洗牌、全角转半角、URL 整链编码、CRLF/LF、相邻重复行去重、大小写互换、句首/词首大写等）；新增「查找替换 / 提取 / 词频」面板，查找替换支持正则与 `$1` 捕获组，提取支持 URL / 邮箱 / IP / 日期 / 引号内容，词频按次数与首次出现排序。
- 列表与重复检测：列表比对支持交集/并集/仅 A/仅 B 四模式与出现次数；重复行检测支持整行/子串偏移长度、保留首次/末次/全部移除、统计不重复项、可复制与导出 TSV。
- 转换器：Cron 支持 6 字段秒级表达式、21 个时区、上次/下次执行与字段标签；JSON-CSV 支持表头开关、类型推断与嵌套对象深展平；颜色支持 148 个 CSS 命名色、名称反查与 11 阶明暗色阶；IP 解析新增整数/十六进制/二进制/PTR、IPv4 映射地址与 IPv6 作用域。
- 图片与 Markdown：图片转换新增精确宽度（保持比例）、JPEG/WebP 自定义背景色与批量队列逐项导出；PNG 3-3-2 量化迁入 `PngOptimizer` 并新增 Floyd–Steinberg 误差扩散抖动；Markdown 支持打开本地文件、导出 `.md` 与导出 HTML。
- 交互与性能：工具搜索索引在启动时预计算，首页收藏/过滤/分组结果按输入与收藏缓存；搜索框与开关行补齐可访问性语义；未注册工具改为显式错误态。
- 新增 `JsonWorkspaceTest`、`TextWorkspaceTest`、`ConverterUpgradeTest`、`MediaUpgradeTest`、`SearchAndEdgeTest` 共 28 项用例。

### Fixed

- 修复 JSON 键排序只支持布尔开关、未覆盖自然/长度/逆序等桌面端模式的问题；裸标量、尾随垃圾与组合语法错误现在可经显式修复恢复。
- 修复 URL 提取把句末标点并入链接的问题；重复行统计在子串/无有效子串场景下正确区分 orphan 行。
- 修复 CSV→JSON 默认类型推断兼容性、表头关闭时输出二维数组以及深展平键顺序问题。
- 修复图片批量转换中单文件失败会阻断其它文件的问题（逐项记录错误与结果）。
- 清理 `runCatching` 返回值未使用、无用表达式、恒真条件等编译告警；`ToggleLine` 改用 `toggleable` 语义。

### Changed

- 版本升至 1.4.0，versionCode 5；`docs/PLAN.md`、`docs/PARITY.md`、`docs/PERF.md`、`docs/RELEASE.md` 与 README 同步至 1.4.0。
- 发版与灰度/回滚流程沿用 1.3.0 门禁：`check.sh`、`release.sh`、`verify-release.sh` 与 CI tag 发布。

### Known limitations

- 仓库内无 Flutter 工程（无 `pubspec.yaml` / `*.dart`），无法进行 1:1 像素对照或同机 Flutter 性能 A/B；基线为桌面端目录与 Salt Player/SaltUI 设计语言。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）；iOS/桌面目标未在当前 Windows 环境构建。
- 保留的工具边界：PDF 表单填写/批注、Office 分页版式还原与 DOCX 写回、Markdown Mermaid/KaTeX、SQL/YAML/TOML 完整 AST、PNG 与 pngquant/OxiPNG 等价度、图片批量打包导出、IP 联网归属地（本地优先不申请网络权限）。

## [1.3.0] - 2026-12-19

在 1.2.0 基础上完成密钥/证书、文本编辑器、图像管线、Office 与交互性能的第二轮质量收口，并修复多项与桌面端的数据互通和状态一致性问题。

### Added

- 密钥与证书：支持 EC SEC1、口令加密 PKCS#8 与传统加密 PEM 私钥（BouncyCastle 1.87/bcpkix），证书解析支持 SAN、KeyUsage、CA、证书链数量与 PKCS#7 证书包；公钥页新增口令输入。
- 文本编辑器：新增纯 Kotlin 语法高亮引擎（JSON/XML/Kotlin/JavaScript/SQL/Markdown/YAML/TOML 与自动识别）、全高可滚动编辑区、语言切换、查找替换与匹配计数；编辑区不再截断长文；草稿与持久化 SAF URI 可靠保存。
- 图像管线：解码按 EXIF Orientation 自动校正；图片转换器新增 100%/75%/50% 尺寸、无损/有损 WebP、质量档位、透明图转 JPEG 白底与后台编码；PNG 压缩保留原始分辨率并展示输出尺寸，超限显式报错而非静默降采样；元数据/QR/色盲模拟后台执行。
- Office：XLSX 支持多工作表名称、公式单元格展示与多表导出；DOCX 提取表格与制表符结构；PPTX 提取标题占位符、正文、备注与图片数；ZIP 增加条目/单文件/总解压上限。
- 工具能力：JSON TypeScript 支持数组字段合并/可选属性/联合类型/特殊键名与根数组；JSONPath 支持切片、过滤与通配；Cron 支持 `@daily`/`@hourly` 等宏；OTP 支持 7 位码、常量时间校验、HOTP 校验与 `otpauth://` 解析；Timestamp 自动识别秒/毫秒/微秒/纳秒并修正初始值；颜色支持 CSS 空格语法与 HSV/CMYK 输入；IPv4 支持掩码形式并拒绝前导零；BasicAuth/JWT 严格校验；Markdown 预览新增大纲跳转、代码块复制与正则预编译；重复行检测展示分组；文本统计补齐全量指标。
- 交互与性能：重计算（格式化、文本处理/比较、Markdown HTML、Cron、Hash、Regex）移至后台线程并防抖；复制操作显示“已复制”反馈；清空最近/恢复收藏增加确认弹窗；收藏页可快捷取消收藏；大屏内容限宽居中。

### Fixed

- AES 密文信封改为与桌面端 WebCrypto 兼容的 `base64(iv(12)+[salt(16)]+ciphertext+tag)`，使用纯 Kotlin PBKDF2-HMAC-SHA256（UTF-8 口令）并支持 64 位 hex / 32 字节 Base64 原始密钥。
- 切换明暗主题不再通过 `key(dark)` 重建内容树，工具输入、滚动与编辑状态不再丢失。
- 搜索期间底栏保持可见，切换标签或进入设置会清理查询；搜索时不再被隐藏的分类筛选器影响结果。
- 修复 PDF 页面控制栏挤压导出按钮、渲染失败时永久“渲染中”、页数无效仍可翻页以及加载阻塞主线程的问题。
- 修复视频转 GIF 修改宽度/帧率后结果卡仍显示旧帧率、默认时长文案不一致的问题。
- 修复 Hash 结果切换大写时 CRC32 未同步大写、BasicAuth 解码密码含冒号/换行时被二次拆分、JWT 校验不检查 `alg`、NanoID/Password/ULID 初始状态与选项不一致、Password 选项变化不自动刷新等问题。
- 输入控件关闭自动纠错/自动大写并区分密码键盘；下拉选项/底栏/卡片/按钮补齐可访问性 role 与选中语义；Primary 按钮前景色改用 OnAccent 提升亮色对比度。
- 修复图片元数据解析截断 BMP/WebP 时的越界崩溃并补充边界测试。

### Changed

- 版本升至 1.3.0，versionCode 4；单元测试 58 → 83 项，新增密钥格式、语法高亮、图像方向/截断、Office 多表/表格/备注、工具正确性等用例。
- 依赖 BouncyCastle 升级至 1.87 并新增 `bcpkix-jdk18on`；打包排除 BouncyCastle 的 META-INF 重复资源。
- `docs/PLAN.md`、`docs/PARITY.md`、`docs/PERF.md`、`docs/RELEASE.md` 与 README 同步至 1.3.0。

### Known limitations

- 仓库内无 Flutter 工程，无法进行 1:1 像素对照或同机 Flutter 性能 A/B；基线仍为桌面端目录与 Miuix/SaltUI 规范。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）；iOS/桌面目标未在当前 Windows 环境构建。
- 重型能力边界保持如实登记：PDF 表单填写/批注、Office 分页版式还原、Markdown Mermaid/KaTeX、SQL/YAML/TOML 完整 AST、PNG 与 pngquant/OxiPNG 等价度、IP 归属地（本地优先不联网）等仍为后续版本目标。

## [1.2.0] - 2026-12-19

在 1.1.0 基础上收口工具能力、修复格式解析边界，并把发版流程升级为带说明与清单的可追溯门禁。

### Added

- 二维码工具新增 SVG 矢量导出（4 模块静区、`shape-rendering="crispEdges"` 与 PNG 双导出）。
- 视频转 GIF 支持片段起点与时长裁剪（自动按视频总时长收敛），帧位图提取后即时回收降低峰值内存；
  全局调色板由 3-3-2 升级为 252 色 6×7×6 均匀调色板。
- 文件夹分析器新增可选「搜索文件内容」：逐行忽略大小写匹配、`路径:行号:摘要` 展示、最多 100 条命中。
- 新增 `PngOptimizer`：逐行尝试 5 种 PNG 滤波器取启发式最优，Deflate level 9 压缩，不透明图输出 RGB、
  透明图输出 RGBA；PNG 压缩器改为后台协程执行并回收量化位图。
- 图片元数据解析扩展相机/镜头/曝光标签与 GPS IFD（十进制度经纬度、海拔、UTC 时间）。
- 公钥解析支持 PKCS#1 RSA 公私钥；加密 PKCS#8 PEM 给出明确解密提示。
- 「关于」页新增应用内更新日志（1.2.0 / 1.1.0 / 1.0.0 双语），与 `CHANGELOG.md` 同源维护。
- 发版自动化：`scripts/changelog-section.sh` 与 CHANGELOG 门禁、`RELEASE_NOTES.md` 与
  `release-manifest.json` 生成、`verify-release.sh` 清单/哈希/字节数校验、CI GitHub Release 发布、
  `scripts/perf-sample.sh` 冷启动/PSS 采样；`check.sh` 增加全部脚本 `bash -n` 静态检查。

### Fixed

- `XmlFormatter.minify` 改为按标签扫描：只删除标签间纯空白节点，保留单行文本内容中的空白、注释与 CDATA；
  格式化器展开的含换行缩进文本仍会裁剪。
- SQL 格式化器：tokenizer 识别 `<>`/`!=`/`<=`/`>=` 等双字符运算符，函数参数内逗号不再换行，
  `GROUP BY`/`ORDER BY`、多表 JOIN 与比较运算符空白规范化。
- YAML 格式化器保留块标量（`|`/`>`）内容并按父级缩进平移，压缩时保留块标量内 `#` 行；
  TOML 格式化器支持多行三引号字符串、引号内 `=`/`#`、表头/数组表规范化与行尾注释保留。
- Markdown 解析新增 GFM 表格、任务列表 `- [ ]`/`- [x]`、删除线、图片，并限制链接仅允许安全协议与相对地址，
  阻断 `javascript:`/`data:` 注入；预览与 HTML 导出同步渲染。
- 密码强度改为按当前勾选字符集与「排除易混淆」实时计算（同时修正原符号集 24→25 的计数偏差）。
- `rememberOpenFile` 读取失败不再静默吞错，错误回传至各工具页展示。
- 图标按钮、工具行、筛选/选项 chip、底栏补充 `Role`、`selected`、`contentDescription` 可访问性语义。

### Changed

- 版本升至 1.2.0，versionCode 3；单测 45 → 58 项，补充格式器/Markdown、GIF/SVG、PNG 编码往返、
  文件夹内容检索、EXIF/GPS、PKCS#1、密码字符集与更新日志版本同步用例。
- `docs/PLAN.md`、`docs/PARITY.md`、`docs/RELEASE.md`、`docs/PERF.md` 与 README 同步到 1.2.0。

### Known limitations

- 仓库内无 Flutter 工程，无法进行 1:1 像素对照或同机 Flutter 性能 A/B；基线为桌面端目录与 Miuix/SaltUI 规范。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）；iOS/桌面目标未在当前 Windows 环境构建。
- 仍保留 14 项 ◐ 边界：PDF 表单填写/批注、Office 分页渲染与版式、Markdown Mermaid/KaTeX/大纲、
  SQL/YAML/TOML 完整 AST、PNG 与 pngquant/OxiPNG 等价度、证书/密钥高级格式、文件夹单文件解析、
  文本编辑器语法高亮、IPv4/IPv6 归属地（按本地优先约束不联网）等，详见 `docs/PARITY.md`。

## [1.1.0] - 2026-12-19

在 1.0.0 基础上完成 UI 库融合、发布完整性门禁、功能补齐与测试加固。

### Added

- SaltUI `SaltTheme` + `Card` 接入 Linear 色板，QraftCard 使用 SaltUI 卡片表面；开关改用
  Miuix 原生 `Switch`，获得弹性滑块、拖拽与触感反馈。
- PDF 阅读器新增 `PdfInspector`：解析 PDF 版本、加密标记、页数、AcroForm 与只读表单字段
  （含 PDF 字面量/十六进制/UTF-16BE 字段名与值），并在界面以只读表单字段弹层展示。
- `scripts/gradle-env.sh`：JDK 17+ 自动解析，兼容 `JAVA_HOME` 指向旧 JDK 的开发机。
- `scripts/verify-release.sh`：校验版本号对齐、SHA256SUMS、APK package/versionCode/versionName、
  不可调试、无额外权限、v2 签名与 APK/AAB 体积预算；`release.sh` 自动调用。
- `scripts/check-parity.sh`：常态化校验移动端 48 个目录 id 与桌面端 `tool-catalog.ts` 一致，
  且每个 id 都有实现入口；接入 `check.sh` 与 CI。
- CI release job 新增 tag 与 `version.properties` 一致性校验。
- 单元测试由 25 项扩充到 45 项：目录契约、收藏/最近使用持久化清洗、设置往返、PDF 解析、
  Base64/GZip/AES/JWT/OTP/IPv4/IPv6/JSON/CSV/Markdown/格式化器边界。

### Fixed

- 首页分类筛选下收藏区未按分类过滤，导致跨分类收藏混入。
- HTML 编解码器图标 glyph 误写为实体字符串 `&lt;`。
- Markdown 预览有序列表错误显示为圆点。
- 文件夹分析器修改文件名搜索词后不重新分析；现在随输入防抖刷新。
- `Base64Codec.decode` 接受非法长度（如单字符）返回空字节；现在拒绝长度 mod 4 == 1 的输入。
- `XmlFormatter.minify` 对格式化后的 XML 残留缩进空白；现在清理标签邻接空白。
- IP 解析器、关于页与 README 中"可选联网查询归属地"的失实描述；移动端不申请网络权限。

### Changed

- 版本升至 1.1.0，versionCode 2。
- 暗色主题副标题由"暖黑画布"改为准确的"中性暗色画布"。
- `Release` 流程补全版本/签名/校验和/体积/权限校验，并同步 `docs/RELEASE.md`、`docs/PARITY.md`、
  `docs/PERF.md` 与 `docs/PLAN.md`。
- 文件夹分析器描述明确为文件名搜索（不含内容 grep）。

### Known limitations

- 部分重型工具仍为首版能力：PDF 无表单填写/批注，Office 无分页渲染与版式保真，Markdown 无
  Mermaid/KaTeX，SQL/YAML/TOML 为启发式格式化，IP 解析不含归属地。
- 详见 `docs/PARITY.md`。

## [1.0.0] - 2026-12-15

首个移动端正式版本。

### Added

- Compose Multiplatform + Miuix + SaltUI 的移动端壳层：首页、搜索、分类筛选、收藏、最近使用、设置与关于。
- 46 个工具，与桌面端目录同 id、同分类、同中英文名称：
  - 编解码：Base64、GZip、HTML、JWT、Basic Auth、证书、公钥、AES。
  - 格式化：JSON、SQL、XML、YAML、TOML。
  - 转换：Cron、IPv4 子网、IP 解析、JSON↔CSV、时间戳、进制、JSON 表格、颜色。
  - 文本：文本处理、比较、列表比对、重复行、Markdown、文件夹分析。
  - 生成：哈希、HMAC、Lorem、密码、UUID、ULID、NanoID、OTP、二维码。
  - 测试：正则、XML/XSD。
  - 编辑器：多标签文本编辑器、PDF 阅读器、Office 查看/编辑。
  - 图像与媒体：图片转换、PNG 压缩、图片元数据、色盲模拟、视频转 GIF。
- 本地优先：无遥测、无账号；文件通过 SAF 读写，不上传。
- 深色/浅色/跟随系统主题，中文/English 双语界面，收藏与最近使用持久化。
- 引擎单测 25 项（RFC 6238、RFC 4180、SHA/MD5/HMAC 向量、子网边界、Cron、序列化等）。

### Known limitations

- 部分重型工具为首版能力：PDF 无表单/批注，Office 无分页渲染，Markdown 无 Mermaid/KaTeX，IP 归属地未联网。
- 详见 `docs/PARITY.md`。
