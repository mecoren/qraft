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
            LText("SaltUI 主题/卡片与 Miuix 原生开关接入 Linear 色板", "SaltUI theme/cards and Miuix native switch integrated with the Linear palette"),
            LText("PDF 检查新增版本、加密标记、页数与 AcroForm 只读表单字段", "PDF inspector adds version, encryption flag, page count and read-only AcroForm fields"),
            LText("新增发布产物校验与 48 项目录对标门禁", "Added release artifact verification and 48-entry catalog parity gate"),
        ),
    ),
    ChangelogEntry(
        version = "1.0.0",
        date = "2026-12-15",
        summary = LText("首个移动端正式版本", "First mobile stable release"),
        changes = listOf(
            LText("Compose Multiplatform + Miuix + SaltUI 壳层与 46 个本地工具", "Compose Multiplatform + Miuix + SaltUI shell with 46 on-device tools"),
            LText("本地优先、无遥测、无网络权限，支持中英双语与明暗主题", "Local-first, no telemetry, no network permission, bilingual with light/dark themes"),
        ),
    ),
)
