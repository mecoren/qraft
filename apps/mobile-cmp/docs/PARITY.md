# Qraft Mobile ↔ 能力矩阵

> 版本：1.10.0 · 46 个工具（与 `apps/desktop-tauri/src/lib/tool-catalog.ts` 同 id / 同分类 / 同双语名称）
> 状态：✅ 完整 · ◐ 可用（有明确差异）· 每行给出证据位置。
> 基线说明：仓库内无 Flutter 工程，移动端对标基线取桌面端工具目录与交互语义，视觉采用 Miuix OS4 原生设计语言。

## 编解码

| 工具 | 状态 | 移动端实现 | 与桌面端差异 |
| --- | --- | --- | --- |
| base64_codec | ✅ | 文本编解码、URL 安全、补齐、Hex 输出；拒绝非法长度；编码/解码双向支持文件输入（编码 ≤8 MiB、解码 ≤12 MiB），解码结果可另存为文件 | 不含二进制内联预览（大文件走另存文件） |
| certificate_decoder | ✅ | X.509 PEM/Base64、多证书与 PKCS#7；主体/签发者/有效期/序列号/签名算法/公钥/指纹、SAN、KeyUsage、扩展用途 EKU、SKI/AKI、CA、证书链数量，可展开完整 ASN.1 结构并复制 | — |
| public_key_decoder | ✅ | X.509 SPKI、PKCS#8、PKCS#1 RSA、EC SEC1、口令加密 PKCS#8 与传统加密 PEM 私钥；展示算法/格式/位数/指纹，以及 RSA 模数与公钥指数、EC 曲线名与公钥点、Ed25519/Ed448 公钥 hex | — |
| gzip_codec | ✅ | 文本 ↔ GZip(Base64)；支持选择文件压缩并保存 `.gz`、读取原始 `.gz` 或 Base64 文本解压/预览/另存，自动识别 gzip 魔数 | — |
| html_codec | ✅ | 命名/数字实体编解码；约 190 个 HTML4/HTML5 常用命名实体（Latin-1、排版、箭头、数学、希腊字母）；支持“非 ASCII 转十六进制实体”档位 | 未收录全部 HTML5 历史别名 |
| jwt_parser | ✅ | 解码、HS256/384/512、RS256/384/512、ES256/384/512、EdDSA（Ed25519/Ed448）签名/校验（PEM 密钥、ECDSA DER↔R‖S），alg 严格检查与 iat/nbf/exp 状态 | — |
| basic_auth_generator | ✅ | 生成/解码 Authorization，大小写不敏感前缀与原始 `user:pass` 兼容 | — |
| aes_crypto | ✅ | AES-256-GCM + PBKDF2-HMAC-SHA256 / 原始密钥；与桌面 WebCrypto 信封互通 | — |

## 测试与格式化

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| regex_tester | ✅ | 匹配、捕获组、替换、i/m/s/x flag；Kotlin/Java/JavaScript/Python 代码生成；后台执行与 200 条展示上限 | JVM 正则语义，无交互式调试器 |
| xml_xsd_tester | ✅ | JAXP 安全校验 | 不加载外部 DTD/Schema |
| json_formatter | ✅ | 格式化/压缩/6 种键排序/TypeScript（对齐/可选/联合/特殊键）；查询支持 JSONPath（切片/过滤/通配/递归）与 JMESPath 引擎（投影/切片/过滤/管道/多选/比较/表达式引用 + 全部标准内置函数）；转换为 YAML/XML/TOML/JSON5/Properties/URL 参数/CSV；显式修复、可折叠树视图与格式嗅探 | JSONPath 不含脚本表达式（函数/过滤场景由 JMESPath 覆盖） |
| sql_formatter | ✅ | 词法感知缩进、关键字大写、注释保留、函数参数与比较运算符规范化；标准/MySQL/PostgreSQL 方言关键字集 | 启发式，非完整 AST 解析 |
| xml_formatter | ✅ | 格式化/压缩；minify 保留文本空白、注释与 CDATA | 固定 2 空格缩进与有限属性布局选项 |
| yaml_formatter | ✅ | 文档级解析/输出：2/4 缩进、递归键排序、注释/锚点/别名/标签/块标量/流式集合/多文档保留、单行 flow 压缩、语法错误行列定位 | 支持 YAML 1.2 常用子集（复杂 `?` 显式键与标签完整语义未覆盖） |
| toml_formatter | ✅ | 文档级解析/输出：表头/数组表/内联表/数组换行与注释保留、多行字符串原样保留、2/4 缩进、等号对齐、键排序、单行压缩、语法错误行列定位 | 支持 TOML 1.0 常用子集（内联表/数组规范化为统一形态，非 Taplo AST 级差异） |

## 生成器

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| hash_calculator | ✅ | MD5/SHA-1/256/384/512/BLAKE3/CRC32，大小写一致；支持选择文件计算哈希（≤32 MiB） | — |
| hmac_generator | ✅ | SHA-1/224/256/384/512，Hex（可选大写）/Base64/Base64URL 输出 | — |
| lorem_ipsum | ✅ | 段落/句数/经典开头 | — |
| password_generator | ✅ | 长度、字符集、排除易混淆、按实际字符集计算强度，选项变化自动刷新 | — |
| qrcode_tool | ✅ | 生成/识别/导出 PNG（最高 1024）与 SVG（4 模块静区） | 识别为图片选择，不含剪贴板粘贴 |
| uuid_generator | ✅ | v1/v4/v7 | — |
| ulid_generator | ✅ | 26 位 Crockford Base32 | — |
| nanoid_generator | ✅ | 长度/自定义字母表 | — |
| otp_generator | ✅ | TOTP/HOTP、倒计时、7/8 位、常量时间校验、`otpauth://` 解析；SHA-1/SHA-256/SHA-512 | — |

## 图像与媒体

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| color_blindness_simulator | ✅ | 四种色觉模拟、预览、导出 | — |
| image_converter | ✅ | EXIF 方向校正、PNG/JPEG/WebP（无损/有损）、100/75/50% 或精确宽度、质量档位、JPEG/WebP 自定义背景、批量队列逐项导出与 ZIP 打包导出、后台编码 | — |
| png_compressor | ✅ | 1/2/4/6 无损优化档（自适应 5 种 PNG 滤波 + Deflate 3/6/8/9）；自适应中位切分调色板（64/128/192/255 色）输出 Indexed PNG（PLTE/tRNS），可选 Floyd–Steinberg 抖动；批量多选逐项压缩并导出 ZIP；后台执行并展示前后体积/尺寸/实际颜色数 | 非 OxiPNG 的穷举过滤器与 zopfli 级别的极限体积优化 |
| image_metadata | ✅ | PNG chunk/pHYs/tEXt/zTXt/iTXt/eXIf、JPEG JFIF/SOF/EXIF（厂商、机型、方向、曝光/光圈/ISO/焦距、ExifVersion、DateTime、GPS/海拔/UTC）/COM、WebP VP8/VP8L/VP8X/EXIF/ANMF、GIF 色表/帧数/透明/隔行/循环/注释、BMP 压缩/方向；截断防护与有界读取 | 不解析厂商 MakerNotes 私有段（与桌面端一致） |
| video_to_gif | ✅ | 片段起始/时长、FPS/宽度、252 色 6×7×6 调色板、帧位图即时回收、纯本地编码 | — |

## 文本与编辑器

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| json_minifier（文本处理） | ✅ | 35 项操作（命名风格/自然排序/全角半角/URL 整链/CRLF 等）+ 7 项统计、查找替换（正则与 `$1`）、URL/邮箱/IP/日期/引号提取、词频；后台计算 | 桌面端部分扩展操作不在移动端列表 |
| text_compare | ✅ | LCS 行差异 + 行内词级高亮（CJK 逐字/符号/空白分片）、忽略大小写/空白、仅显示变更行、标准 unified patch（头/hunk/上下文）复制、LazyColumn 全量渲染、后台计算 | 超大文本（DP 单元 >250 万）退化为前后缀对齐后仍输出全部行 |
| list_comparer | ✅ | 交集/并集/仅 A/仅 B 四模式、出现次数、忽略大小写/首尾空白/排序 | — |
| duplicate_detector | ✅ | 整行/子串模式（偏移与长度）、保留首次/末次/全部移除、统计不重复项、分组展示、复制与 TSV 导出 | — |
| markdown_editor | ✅ | 块级预览（标题/列表/引用/代码/表格/任务列表/删除线）、大纲跳转、代码块复制、安全链接、打开/导出 `.md`/导出 HTML；行内公式线性渲染 + 块级公式二维排版（`LatexLayout`：分式横线堆叠、根号覆盖线、上下标错位、矩阵方括号、常用符号/文本）；Mermaid 原生 Canvas 预览支持流程图、时序图、饼图、状态图、类图、ER 图；HTML 导出保留 `math-block` 与 `pre.mermaid` | 公式为纯 Compose 二维排版非 KaTeX 全命令集；Mermaid 为常用子集原生渲染（非全部图表类型/交互） |
| folder_analyzer | ✅ | SAF 递归统计、文本行/词、文件名搜索与内容搜索（关键词/正则，100 条上限）；单文件检查模式：扩展名分类、魔数嗅探、NUL 二进制判定、BOM/UTF-8/GBK 解码、行/词/字符、SHA-256 与前 30 行预览（口径对齐桌面端 `folder_analyzer/file`） | 单次检查读取上限 64 MiB（与桌面端一致） |
| text_editor | ✅ | 多标签、语法高亮（JSON/XML/Kotlin/JS/SQL/Markdown/YAML/TOML/自动）、查找替换、打开/另存、持久 URI 与草稿、全高滚动 | 无文件夹树、LSP 与文件历史 |
| pdf_editor | ✅ | 阅读、翻页、缩放、导出副本；PDF 版本/页数/加密标记；PDFBox-Android 读写 AcroForm（文本/复选/单选/下拉/列表填写并刷新外观，CJK 退回 NeedAppearances）；文本/便签/高亮/删除线叠加批注（点按页面定位，可多页/移除）；逐项容错（越界页/非 WinAnsi 文本跳过并回报 errors） | 批注文本使用 Helvetica（非拉丁字符跳过并提示，与桌面 pdf-lib 口径一致）；加密 PDF 仅展示元数据；不提供自由手写签名 |
| office_editor | ✅ | docx 分页纸张预览（按显示宽度拍版、显式分页符、约 30 行/页）、段落点按编辑与 XML 写回（保留 `pPr`/首 `rPr`、OOXML 转义、索引对齐表格内段落）、表格预览；pptx 标题/正文/备注/图片数；xlsx 多工作表与公式单元格编辑并多表导出；旧版 doc/xls/ppt 转换指引 | 分页为近似拍版非 Word 版式引擎；仅支持段落文本编辑（不保留同段多 run 富文本差异） |

## 转换器

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| cron_parser | ✅ | 5/6 字段（含秒级）、21 个时区、上次/下次执行、`@daily`/`@hourly` 等宏、字段标签与跳步搜索 | — |
| ipv4_subnet_calculator | ✅ | IP/CIDR 与掩码形式、网络/掩码/广播/主机范围/类别 | — |
| json_csv_converter | ✅ | RFC 4180、引号转义、逗号/分号/Tab/竖线、表头开关、类型推断、深展平 | — |
| ip_parser | ✅ | IPv4/IPv6、CIDR、压缩形式、整数/十六进制/二进制/PTR、IPv4 映射地址与 IPv6 作用域；用户显式点击时经白名单域名 ip-api.com 查询归属地、国家旗帜、地区/城市、ISP、ASN/组织、时区、邮编、坐标、反向 DNS 与移动/代理/托管特征（也支持查询本机公网 IP） | 仅显式触发，不自动联网；明文 HTTP 白名单仅 ip-api.com；不请求 flagcdn（旗帜本地推导） |
| timestamp_converter | ✅ | 自动秒/毫秒/微秒/纳秒、17 个时区、ISO 与可读格式 | — |
| number_base_converter | ✅ | 2–36 任意精度、8/16/32/64 位补码、逗号/下划线分隔、前缀 | — |
| json_array_table | ✅ | 表格预览、TSV/CSV | — |
| color_converter | ✅ | HEX/RGB/HSL/HSV/CMYK、CSS 空格语法、148 个 CSS 命名色与名称反查、11 阶明暗色阶、白底/黑底 WCAG 对比度与 AA/AAA 分级 | — |

## 审计结论（2026-12-27，1.11.0 进行中）

- 1.11.0 性能收口：100k 位大数进制转换改走平台 `BigInteger`（本机 69ms 可往返）；Base64 解码/URL 整链编码/文本统计/语言识别热路径去分配与去重复正则；Base64/GZip/HTML/JWT/HMAC/证书/公钥/进制/JSON 嗅探等重计算移入后台防抖；PDFBox 资源改为首次使用 PDF 时懒初始化；单测 235 → 240。
- 1.11.0 功能收口：证书新增 EKU/SKI/AKI 与完整 ASN.1 结构查看/复制；公钥解析新增 RSA 模数/指数、EC 曲线/公钥点、Ed25519/Ed448 公钥 hex；GZip 支持文件压缩/解压/保存与原始 `.gz` 自动识别；Base64 解码支持文件输入；颜色转换器新增 WCAG 对比度与 AA/AAA 分级；能力矩阵保持 46 ✅ / 0 ◐。
- 1.11.0 表现力收口：页面转场按前进/返回方向滑入退回；首页工具行按压缩放、筛选 chip 选中弹簧放大、搜索胶囊聚焦描边联动、分组色条与分类图标渐变描边；复制/清空/芯片/结果卡反馈动效；统计数字滚动、主题预览缩放描边与底栏宽度弹簧；动效只走绘制层，无新增依赖。

## 审计结论（2026-12-27，1.10.0）

- 1.10.0 性能收口：`DiffEngine` 线性空间 Myers、语法高亮后台 16ms 防抖、搜索命中高亮与编辑器/Markdown 渲染缓存、热路径去除重复正则编译、预置 `Json` 实例复用；20k 行重排与随机序列参照 LCS 单测通过。
- 1.10.0 功能收口：新增 BLAKE3 与 JWT EdDSA；哈希文件摘要（≤32 MiB）、Base64 文件编码（≤8 MiB）与解码字节另存；HTML 命名实体约 190 个；单测 207 → 235 项。
- 1.10.0 表现力：8 分类明暗识别色、弹簧按压缩放、首页列表 `animateItem`、搜索胶囊聚焦反馈；默认开启 OS4 栏模糊并补齐顶栏渐变遮罩。
- 1.10.0 依赖与发版：Okio 3.19.0、kotlinx-datetime 0.9.1；版本 1.10.0/12；纯 Miuix 单栈依赖与源码扫描保持零违规；能力矩阵 46 ✅ / 0 ◐。
- 46/46 工具均有可运行实现，无占位页；目录 id/分类/双语名称与桌面端一致（`check-parity.sh` 48 个 id 含 settings/extensions）。
- 1.9.0 交互与双语收口：触感设置统一注入 `LocalHapticFeedback` 并覆盖 Miuix 控件与自定义点击；预测返回开关接入 `PredictiveBackHandler`；英文错误本地化覆盖 202 条固定引擎错误与动态模板，IP 归属地按界面语言请求；单测 201 → 207 项。
- 1.9.0 发布门禁：`verify-release.sh` 额外校验源码 `network_security_config.xml` 白名单必须且只能是 `ip-api.com` 且 `base-config` 禁止明文。
- 1.8.1 质量加固：Android Lint 阻断清零并纳入 `check.sh` / `release.sh`；纯 Miuix 源码扫描扩展至 `BasicText`/`BasicTextField`、`AndroidView`/`viewinterop`、`android.widget`，启动图标补齐 Android 13 单色层；CI 发布后强制清理临时签名材料。
- 201 项单元测试全绿（`--rerun-tasks`）；1.8.0 新增设置边界、旧键兼容与外观枚举持久化 3 项，
  并修复 `fontScale` / `contentScale` 为 `NaN` 时未回退默认值的问题。
- 1.8.0 完成纯 Miuix 单栈收口：移除 SaltUI，接入 Miuix blur/glass/material/preference；首页搜索、`CodeArea`
  与语法高亮编辑器全部改用 Miuix `TextField`；`parity-report.sh` 源码扫描确认 Material/SaltUI/原生 `BasicTextField` 零命中。
- 1.7.0 完成剩余 5 个工具能力收口；能力矩阵保持 **46 ✅ / 0 ◐**：
  `png_compressor` 升级自适应调色板 Indexed PNG，`ip_parser` 增加显式白名单归属地查询，
  `pdf_editor` 支持表单填写与四类批注，`office_editor` 支持 docx 分页与段落编辑写回，
  `markdown_editor` 支持块级二维公式与六类 Mermaid 图表。
- 交互骨架（首页、搜索、分类、收藏、最近、设置、主题设置、关于、更新日志、深色模式、返回栈）与桌面端信息架构一致；
  主题、卡片、顶栏、底栏、图标与输入控件均使用 Miuix 原生组件，OS4 横向分页主页签与玻璃胶囊底栏保留 Miuix 动效，Mermaid 图表带无障碍描述。
- 交互与性能：主题切换不重建内容树；搜索保留底栏；配置选项芯片自动换行不裁切；搜索索引首次搜索时惰性构建；
  格式化、比较、正则、哈希、Cron 等重计算在后台线程防抖执行；图片解码/转换/压缩与 Office/PDF 解析均在 IO/Default 线程。
- 发版门禁：`scripts/check.sh`（单测 + Debug + TODO + 目录对标 + `parity-report --check` + 脚本语法）、`scripts/release.sh`
  （通用 + 4 分 ABI APK 与 AAB）、`scripts/verify-release.sh`（版本/多 ABI 原生库/签名/体积/权限/清单）、
  `scripts/parity-report.sh`（生成 `docs/PARITY_REPORT.md` 含源码 UI 依赖扫描）、`scripts/promote-release.sh`（灰度推进与回滚记录）；
  CI `mobile-cmp.yml` 走 `check.sh`、校验 tag ↔ version，并在 tag 构建通过后发布 GitHub Release。
