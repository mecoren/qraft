package cn.wait.qraft.mobile.core

data class ChangelogEntry(
    val version: String,
    val date: String,
    val summary: LText,
    val changes: List<LText>,
)

/** 应用内更新日志，与 `apps/mobile-cmp/CHANGELOG.md` 同源维护，中英文成对。 */
val APP_CHANGELOG: List<ChangelogEntry> = listOf(
    ChangelogEntry(
        version = "1.11.0",
        date = "2026-12-27",
        summary = LText("运行时性能、功能覆盖与 UI 表现力专项收口", "Runtime performance, feature coverage and UI expressiveness pass"),
        changes = listOf(
            LText("大数进制转换改用平台 BigInteger（100k 位本机 69ms）；Base64/URL/文本统计/语言识别热路径去分配与去重复正则，重计算统一后台防抖，PDFBox 资源懒初始化", "Big-number base conversion now uses platform BigInteger (100k digits in 69ms locally); Base64/URL/text stats/language detection hot paths drop allocations and repeat regex compiles, heavy work moves off the main thread and PDFBox resources load lazily"),
            LText("证书新增 EKU/SKI/AKI 与完整 ASN.1 结构；公钥新增 RSA 模数/指数、EC 曲线/公钥点与 EdDSA 公钥 hex", "Certificates add EKU/SKI/AKI and full ASN.1 structure; keys add RSA modulus/exponent, EC curve/point and EdDSA public key hex"),
            LText("GZip 支持文件压缩/解压/保存与自动识别，Base64 解码支持文件输入；颜色工具新增 WCAG 对比度与 AA/AAA 分级", "GZip adds file compress/decompress/save with auto-detection, Base64 decode accepts files, and the color tool adds WCAG contrast with AA/AAA grades"),
            LText("页面转场按前进/返回方向滑入退回；按压/复制/筛选/主题预览/统计数字与底栏宽度动效增强；版本升至 1.11.0 / 13，单测 235 → 243", "Screen transitions now respect forward/back direction; press/copy/filter/theme-preview/stat-number and bottom-bar motion are richer; version bumped to 1.11.0 / 13 with 243 unit tests"),
        ),
    ),
    ChangelogEntry(
        version = "1.10.0",
        date = "2026-12-27",
        summary = LText("性能、表现力与功能覆盖收口，BLAKE3/文件能力与 1.10.0 正式发版", "Performance, expressiveness and feature closure with BLAKE3, file capabilities and the 1.10.0 release"),
        changes = listOf(
            LText("差异引擎改为线性空间 Myers 并去除词级 DP 上限，语法高亮后台防抖、搜索命中高亮与编辑器/Markdown 渲染缓存", "Diff engine now uses linear-space Myers without word-level DP caps, syntax highlighting runs debounced off the main thread, and search hits plus editor/Markdown renders are highlighted and cached"),
            LText("热路径消除正则重复编译；默认开启 OS4 栏模糊并对齐顶栏渐变遮罩", "Hot paths stop recompiling regexes; OS4 bar blur is enabled by default and the top bar gradient mask is aligned"),
            LText("新增 BLAKE3 与 JWT EdDSA；哈希支持文件摘要，Base64 支持文件编码与解码另存，HTML 实体扩展至约 190 个", "Added BLAKE3 and JWT EdDSA; hashing supports file digests, Base64 supports file encoding and decoded file export, and HTML entities expand to about 190"),
            LText("8 分类新增明暗识别色，按压缩放弹簧微动效、首页列表 animateItem 与搜索胶囊聚焦反馈", "Eight categories gain light/dark accents, with spring press-scale feedback, home list animateItem motion and search pill focus feedback"),
            LText("升级 Okio 3.19.0 与 kotlinx-datetime 0.9.1；版本升至 1.10.0 / 12，单测 207 → 235 项", "Upgraded Okio 3.19.0 and kotlinx-datetime 0.9.1; version bumped to 1.10.0 / 12 with 235 unit tests"),
        ),
    ),
    ChangelogEntry(
        version = "1.9.0",
        date = "2026-12-21",
        summary = LText("触感与预测返回真实接线、英文错误本地化与发布门禁加固", "Wired haptics and predictive back, localized errors and hardened release gates"),
        changes = listOf(
            LText("触感设置统一注入 Miuix 控件与自定义点击，支持关闭/系统/自定义强度与反向效果", "Haptics now apply to Miuix controls and custom clicks, honoring off/system/custom strength and reverse effects"),
            LText("预测返回开关接入 PredictiveBackHandler 与手势进度转场，关闭时回退传统返回", "Predictive back now drives PredictiveBackHandler and gesture-progress transitions, falling back to legacy back when disabled"),
            LText("英文界面引擎错误全部本地化，IP 归属地按界面语言请求；发布校验仅允许 ip-api.com 明文白名单", "English engine errors are localized, IP geolocation follows the interface language, and release checks allow only the ip-api.com cleartext whitelist"),
            LText("版本升至 1.9.0 / 11，单测 201 → 207 项", "Version bumped to 1.9.0 / 11 with 207 unit tests"),
        ),
    ),
    ChangelogEntry(
        version = "1.8.1",
        date = "2026-12-21",
        summary = LText("Android Lint 阻断修复、纯 Miuix 门禁加固与发布流程收口", "Android Lint fixes, stricter Miuix-only gate and release hardening"),
        changes = listOf(
            LText("修复 API 27/33 系统栏与返回回调的属性兼容告警，补齐 Android 13 单色启动图标", "Fixed API 27/33 bar and back-callback attribute compatibility and added an Android 13 monochrome launcher icon"),
            LText("check/release 门禁纳入 Android Lint；纯 Miuix 扫描覆盖 BasicText、AndroidView、viewinterop 与 android.widget", "check/release gates now run Android Lint; Miuix-only scan covers BasicText, AndroidView, viewinterop and android.widget"),
            LText("CI 发布后清理临时签名材料；版本升至 1.8.1 / 10，单测保持 201 项", "CI cleans temporary signing material after release; version bumped to 1.8.1 / 10 with 201 unit tests"),
        ),
    ),
    ChangelogEntry(
        version = "1.8.0",
        date = "2026-12-21",
        summary = LText("纯 Miuix 单栈收口：OS4 全页面、主题设置与输入组件统一", "Miuix-only stack: OS4 screens, theme settings and unified inputs"),
        changes = listOf(
            LText("移除 SaltUI，接入 Miuix blur/glass/material/preference：OS4 玻璃顶底栏、浮动胶囊底栏与横向分页主页签", "Removed SaltUI and adopted Miuix blur/glass/material/preference: OS4 glass bars, floating capsule navigation and paged home tabs"),
            LText("新增主题设置页：明暗预览、20 种主题色/自定义种子色、9 种调色风格、纯黑、栏样式、模糊、字体/内容缩放与触感设置", "Added theme settings: light/dark previews, 20 colors/custom seed, 9 palette styles, pure black, bar styles, blur, font/content scale and haptics"),
            LText("首页搜索、CodeArea 与高亮编辑器全部改用 Miuix TextField；门禁扫描禁止 Material/SaltUI/BasicTextField", "Home search, CodeArea and syntax editor now use Miuix TextField; gate forbids Material/SaltUI/BasicTextField"),
            LText("修复搜索快速输入丢字符、NaN 缩放未回退与自定义颜色取消仍生效；单测 198 → 201", "Fixed dropped characters in fast search typing, NaN scale fallback and cancelled custom color applying; unit tests 198 → 201"),
        ),
    ),
    ChangelogEntry(
        version = "1.7.0",
        date = "2026-12-20",
        summary = LText("Miuix 原生视觉 1:1 迁移、剩余工具全部收口与 46/46 完整能力矩阵", "Native Miuix visual migration, closure of all remaining tools and a full 46/46 capability matrix"),
        changes = listOf(
            LText("重构主题与首页：Miuix 原生明暗色板、#101010 暗底、46dp 搜索胶囊、分组卡片列表与胶囊底栏", "Themes and home rebuilt with native Miuix light/dark palette, #101010 dark canvas, 46dp search pill, grouped card list and capsule navigation"),
            LText("PNG 压缩支持自适应中位切分调色板（64/128/192/255 色）Indexed PNG 与批量 ZIP 导出", "PNG compression adds median-cut indexed palettes (64/128/192/255 colors) and batch ZIP export"),
            LText("IP 解析器支持显式查询归属地/ISP/ASN/时区/坐标，仅白名单访问 ip-api.com", "IP parser adds on-demand geolocation/ISP/ASN/timezone/coordinates with whitelisted ip-api.com access only"),
            LText("PDF 编辑器支持 AcroForm 表单填写写回与文本/便签/高亮/删除线批注叠加", "PDF editor adds AcroForm filling writeback and text/note/highlight/strike annotation overlays"),
            LText("Office 工具支持 docx 分页纸张预览、段落编辑写回与导出", "Office tools add docx paginated paper preview, paragraph editing writeback and export"),
            LText("Markdown 块级公式二维排版，Mermaid 新增饼图/状态图/类图/ER 图预览；单测 171 → 197", "Markdown adds 2D block math and Mermaid pie/state/class/ER previews; unit tests 171 → 197"),
        ),
    ),
    ChangelogEntry(
        version = "1.6.0",
        date = "2026-12-20",
        summary = LText("工具深度收口、Markdown 数学与图表预览、依赖升级与动效精修", "Deeper tool parity, Markdown math/diagram preview, dependency upgrades and motion polish"),
        changes = listOf(
            LText("文本比较支持行内词级差异、标准统一补丁与全量渲染；文件夹分析新增单文件检查模式", "Text compare adds word-level inline diff, standard unified patches and full-list rendering; folder analyzer adds single-file inspection"),
            LText("图片元数据补齐 PNG 文本/物理尺寸/EXIF、JPEG 子 IFD、WebP EXIF/动画与 GIF 块扫描", "Image metadata adds PNG text/pHYs/EXIF, JPEG sub-IFD, WebP EXIF/animation and GIF block scanning"),
            LText("JSON 新增 JMESPath 引擎与 YAML/XML/TOML/JSON5/Properties/URL/CSV 转换", "JSON adds a JMESPath engine and conversion to YAML/XML/TOML/JSON5/Properties/URL/CSV"),
            LText("YAML / TOML 格式化升级为文档级解析输出，支持缩进、键排序、对齐与错误行列", "YAML / TOML formatters become document-level parsers with indent, key sorting, alignment and line/column errors"),
            LText("Markdown 支持数学公式与 Mermaid 流程图/时序图原生预览；芯片/底栏动效与无障碍精修", "Markdown adds math formulas and native Mermaid flowchart/sequence previews; chip/tab motion and accessibility polish"),
            LText("依赖升级至 AGP 9.5.3 / Gradle 9.9.4 与新版本 KotlinX/AndroidX；单测 123 → 171", "Dependencies upgraded to AGP 9.5.3 / Gradle 9.9.4 with newer KotlinX/AndroidX; unit tests 123 → 171"),
        ),
    ),
    ChangelogEntry(
        version = "1.5.0",
        date = "2026-12-20",
        summary = LText("工具能力收口、UI/性能精修与发版对标机制", "Tool capability closure, UI/performance polish and release/parity tooling"),
        changes = listOf(
            LText("HMAC 支持 Base64/Base64URL 输出；OTP 支持 SHA-256/512；JWT 支持 HS384/512 与 RS/ES256/384/512", "HMAC adds Base64/Base64URL output; OTP adds SHA-256/512; JWT adds HS384/512 and RS/ES256/384/512"),
            LText("正则测试新增扩展模式 x 与 Kotlin/Java/JavaScript/Python 代码生成", "Regex tester adds extended mode x and Kotlin/Java/JavaScript/Python code generation"),
            LText("HTML 支持非 ASCII 转义；进制新增 8/16/32/64 位补码；时间戳时区扩至 17 项", "HTML adds non-ASCII escaping; number base adds 8/16/32/64-bit two's complement; timestamp expands to 17 zones"),
            LText("JSON 支持 JMESPath 风格路径与格式嗅探；SQL 支持 MySQL/PostgreSQL 方言；文件夹内容支持正则搜索", "JSON supports JMESPath-style paths and format sniffing; SQL adds MySQL/PostgreSQL dialects; folder content search supports regex"),
            LText("PNG 量化支持 256/64 色调色板；图片批量支持 ZIP 导出；选项芯片自动换行、搜索索引惰性构建；单测 111 → 123", "PNG quantization adds 256/64-color palettes; batch images export as ZIP; option chips wrap, search index is lazy; unit tests 111 → 123"),
        ),
    ),
    ChangelogEntry(
        version = "1.4.0",
        date = "2026-12-20",
        summary = LText("JSON 工作台、文本与转换器深度补齐及图片批量增强", "JSON workbench, text/converter depth and batch image enhancements"),
        changes = listOf(
            LText("JSON 支持显式修复（围栏/注释/单引号/裸键/缺逗号冒号/括号/NDJSON）、可折叠树视图与 6 种键排序模式", "JSON adds explicit repair (fences/comments/single quotes/bare keys/missing separators/brackets/NDJSON), a collapsible tree view and 6 key-sort modes"),
            LText("文本处理扩展至 35 项操作，并新增查找替换、预设提取与词频统计；列表比对支持四模式与计数；重复检测支持子串、三种去重与 TSV 导出", "Text processing expands to 35 operations plus find/replace, preset extraction and word frequency; list comparison adds four modes with counts; duplicate detection adds substring, three dedupe modes and TSV export"),
            LText("Cron 支持秒级六字段、时区与上次执行；JSON-CSV 支持表头/类型推断/深展平；颜色支持 148 个 CSS 命名色与明暗色阶；IP 增加整数/HEX/二进制/PTR/映射地址", "Cron supports 6-field seconds, time zones and previous runs; JSON-CSV adds header/inference/deep flatten; colors add 148 CSS names and shade scales; IP adds integer/hex/binary/PTR/mapped address"),
            LText("图片转换支持精确宽度、自定义背景与批量队列；PNG 量化支持 Floyd–Steinberg 抖动；Markdown 支持打开与导出文件", "Image converter adds exact width, custom backgrounds and batch queue; PNG quantization adds Floyd–Steinberg dithering; Markdown opens and exports files"),
            LText("搜索索引预计算与首页过滤缓存，补齐可访问性语义并清理占位分支；单元测试 83 → 111 项", "Precomputed search index and cached home filters, accessibility semantics and no placeholder branch; unit tests 83 → 111"),
        ),
    ),
    ChangelogEntry(
        version = "1.3.0",
        date = "2026-12-19",
        summary = LText("密钥证书、编辑器、图像与 Office 质量收口", "Key/certificate, editor, image and Office quality closure"),
        changes = listOf(
            LText("密钥支持 EC SEC1 与口令加密 PKCS#8/PEM；证书解析 SAN、KeyUsage、CA 与 PKCS#7 证书链", "Keys support EC SEC1 and passphrase-encrypted PKCS#8/PEM; certificates decode SAN, KeyUsage, CA and PKCS#7 chains"),
            LText("文本编辑器新增语法高亮、查找替换与全高滚动，并可靠保存草稿与持久 URI", "Text editor adds syntax highlighting, find/replace and full-height scrolling with reliable drafts and persisted URIs"),
            LText("图片按 EXIF 方向校正；转换器新增尺寸/无损 WebP/后台编码；PNG 压缩拒绝隐式降采样", "Images are EXIF-orientation corrected; converter adds resize/lossless WebP/background encoding; PNG compression no longer silently downsamples"),
            LText("Office 支持 XLSX 多工作表与公式、DOCX 表格、PPTX 备注与图片计数", "Office supports multi-sheet XLSX formulas, DOCX tables and PPTX notes/image counts"),
            LText("AES 信封与桌面端 WebCrypto 互通；JSONPath 过滤/切片、Cron 宏、OTP 7 位与 otpauth URI、Timestamp 自动单位", "AES envelope interoperates with desktop WebCrypto; JSONPath filters/slices, Cron macros, 7-digit OTP and otpauth URI, automatic timestamp units"),
            LText("重计算移至后台线程并防抖；修复主题切换丢状态、搜索底栏消失、复制反馈与清空确认", "Heavy computation runs off the main thread with debounce; fixes theme-switch state loss, hidden bottom bar in search, copy feedback and clear confirmations"),
        ),
    ),
    ChangelogEntry(
        version = "1.2.0",
        date = "2026-12-19",
        summary = LText("功能收口、解析正确性与发版自动化", "Capability closure, parser correctness and release automation"),
        changes = listOf(
            LText("二维码新增 SVG 矢量导出；视频转 GIF 支持片段起点并即时回收帧位图", "QR codes export to SVG; Video to GIF supports clip start with immediate frame recycling"),
            LText("PNG 压缩器改用自适应滤波 + Deflate 9 后台重编码；文件夹分析器支持内容检索", "PNG compressor uses adaptive filters + Deflate 9 off the main thread; folder analyzer adds content search"),
            LText("Markdown 支持表格、任务列表与删除线；XML / YAML / TOML / SQL 格式化修复边界", "Markdown adds tables, task lists and strikethrough; XML / YAML / TOML / SQL formatters fix edge cases"),
            LText("EXIF 支持 GPS 与更多相机字段；公钥解析支持 PKCS#1 RSA 公私钥", "EXIF reads GPS and more camera fields; key decoder supports PKCS#1 RSA keys"),
            LText("发版流程新增更新日志校验、发布清单与性能采样脚本", "Release flow adds changelog gating, release manifest and perf sampling script"),
        ),
    ),
    ChangelogEntry(
        version = "1.1.0",
        date = "2026-12-19",
        summary = LText("UI 库融合、发布完整性门禁与功能补齐", "UI library integration, release integrity gate and feature closure"),
        changes = listOf(
            LText("Miuix 原生卡片与开关接入 Linear 色板", "Native Miuix cards and switches integrated with the Linear palette"),
            LText("PDF 检查新增版本、加密标记、页数与 AcroForm 只读表单字段", "PDF inspector adds version, encryption flag, page count and read-only AcroForm fields"),
            LText("新增发布产物校验与 48 项目录对标门禁", "Added release artifact verification and 48-entry catalog parity gate"),
        ),
    ),
    ChangelogEntry(
        version = "1.0.0",
        date = "2026-12-15",
        summary = LText("首个移动端正式版本", "First mobile stable release"),
        changes = listOf(
            LText("Compose Multiplatform + Miuix 壳层与 46 个本地工具", "Compose Multiplatform + Miuix shell with 46 on-device tools"),
            LText("本地优先、无遥测、无网络权限，支持中英双语与明暗主题", "Local-first, no telemetry, no network permission, bilingual with light/dark themes"),
        ),
    ),
)
