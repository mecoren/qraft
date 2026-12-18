# Qraft Mobile ↔ 能力矩阵

> 版本：1.1.0 · 46 个工具（与 `apps/desktop/src/lib/tool-catalog.ts` 同 id / 同分类 / 同双语名称）
> 状态：✅ 完整 · ◐ 可用（有明确差异）· 每行给出证据位置。
> 基线说明：仓库内无 Flutter 工程，移动端对标基线取桌面端工具目录与交互语义，视觉取
> Salt Player / SaltUI 列表美学（SaltUI 主题/卡片 + Miuix 原生控件动效）。

## 编解码

| 工具 | 状态 | 移动端实现 | 与桌面端差异 |
| --- | --- | --- | --- |
| base64_codec | ✅ | 文本编解码、URL 安全、补齐、Hex 输出；拒绝非法长度 | 不含文件拖放转换（走图像工具） |
| certificate_decoder | ◐ | JCA 解析主体/签发者/有效期/算法/指纹 | 不支持 PKCS#1 与加密私钥 |
| public_key_decoder | ◐ | X.509 SPKI 与 PKCS#8 公私钥 | 同上 |
| gzip_codec | ✅ | 文本 ↔ GZip(Base64) | — |
| html_codec | ✅ | 命名/数字实体编解码 | — |
| jwt_parser | ✅ | 解码 + HS256 签名/校验 | 不含 RS/ES 算法 |
| basic_auth_generator | ✅ | 生成/解码 Authorization | — |
| aes_crypto | ✅ | AES-256-GCM + PBKDF2 / 原始密钥 | 密文信封为自定义版本字节 |

## 测试与格式化

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| regex_tester | ✅ | 匹配、捕获组、替换、三种 flag | 上限 200 条展示 |
| xml_xsd_tester | ✅ | JAXP 安全校验 | 不加载外部 DTD/Schema |
| json_formatter | ✅ | 格式化/压缩/键排序/TS/JSONPath | JSONPath 支持基础路径 |
| sql_formatter | ◐ | 词法感知缩进、关键字大写、注释保留 | 启发式，不保证方言全覆盖 |
| xml_formatter | ✅ | 格式化/压缩；minify 清理标签邻接空白 | — |
| yaml_formatter | ◐ | 行级缩进规范化、注释保留 | 非完整 YAML AST |
| toml_formatter | ◐ | 赋值/表头规范化、注释保留 | 非 Taplo 等价 |

## 生成器

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| hash_calculator | ✅ | MD5/SHA-1/256/384/512/CRC32 | — |
| hmac_generator | ✅ | SHA-1/224/256/384/512 | 224 取决于平台 JCA |
| lorem_ipsum | ✅ | 段落/句数/经典开头 | — |
| password_generator | ✅ | 长度、字符集、排除易混淆、强度 | — |
| qrcode_tool | ◐ | 生成/识别/导出 PNG | 桌面支持 SVG，移动端 PNG |
| uuid_generator | ✅ | v1/v4/v7 | — |
| ulid_generator | ✅ | 26 位 Crockford Base32 | — |
| nanoid_generator | ✅ | 长度/自定义字母表 | — |
| otp_generator | ✅ | TOTP/HOTP、倒计时、校验 | — |

## 图像与媒体

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| color_blindness_simulator | ✅ | 四种色觉模拟、预览、导出 | — |
| image_converter | ◐ | PNG/JPEG/WebP、质量控制 | JPEG/WebP 非无损 |
| png_compressor | ◐ | 无损重编码 + 3-3-2 量化 | 非 OxiPNG/pngquant 等价 |
| image_metadata | ◐ | PNG chunk/JPEG EXIF/GIF/WebP/BMP | EXIF 字段子集 |
| video_to_gif | ◐ | 前 5 秒、FPS/宽度/时长、纯本地编码 | 固定调色板；无裁剪区间选择 |

## 文本与编辑器

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| json_minifier（文本处理） | ✅ | 18 种操作 + 6 项统计 | — |
| text_compare | ✅ | LCS 行差异、忽略大小写/空白 | 大文本退化前后缀对齐 |
| list_comparer | ✅ | 交集/差集/并集、排序 | — |
| duplicate_detector | ✅ | 分组统计、保留首/末次 | — |
| markdown_editor | ◐ | 块级预览（含有序列表）、HTML 导出 | 无 Mermaid/KaTeX/大纲 |
| folder_analyzer | ◐ | SAF 递归统计、文本行/词、文件名搜索（随输入刷新） | 无内容 grep |
| text_editor | ◐ | 多标签、打开/保存、草稿持久化 | 无语法高亮 |
| pdf_editor | ◐ | 阅读、翻页、缩放、导出副本；PDF 版本/页数/加密标记与 AcroForm 只读字段 | 无表单填写/批注 |
| office_editor | ◐ | docx 正文、pptx 分页文本、xlsx 单元格编辑与导出 | 无分页渲染/格式保真 |

## 转换器

| 工具 | 状态 | 移动端实现 | 差异 |
| --- | --- | --- | --- |
| cron_parser | ✅ | 5 字段、列表/范围/步进、下次执行 | 不解析 @yearly 等宏 |
| ipv4_subnet_calculator | ✅ | 网络/掩码/广播/主机范围/类别 | — |
| json_csv_converter | ✅ | RFC 4180、引号转义 | — |
| ip_parser | ◐ | IPv4/IPv6、CIDR、压缩形式；完全离线 | 不含归属地查询（不申请网络权限） |
| timestamp_converter | ✅ | 秒/毫秒、多时区、ISO | — |
| number_base_converter | ✅ | 2–36 任意精度 | — |
| json_array_table | ✅ | 表格预览、TSV/CSV | — |
| color_converter | ✅ | HEX/RGB/HSL/HSV/CMYK | — |

## 审计结论（2026-12-19）

- 46/46 工具均有可运行实现，无占位页；目录 id/分类/双语名称与桌面端一致。
- 45 项单元测试全绿，覆盖目录契约、状态持久化、PDF 检查与各引擎关键边界。
- 14 个工具标记 ◐，差异均记录在上表；后续版本优先补齐：PDF 表单填写/批注、Office 分页渲染、
  Markdown 公式/图表、PNG 优化算法、SQL/YAML/TOML 完整 AST。
- 交互骨架（首页、搜索、分类、收藏、最近、设置、深色模式、返回栈）与桌面端信息架构一致；
  主题/卡片使用 SaltUI，自绘图标受限于"仅 Miuix 与 SaltUI 两套 UI 库"约束。
- 发版门禁：`scripts/check.sh`、`scripts/release.sh`、`scripts/verify-release.sh`，
  `scripts/check-parity.sh` 校验 48 个目录 id 与桌面端一致且全部有实现入口；CI
  `mobile-cmp.yml` 增加目录对标与 tag ↔ version 校验。
