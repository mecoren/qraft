# GPUI 壳全量能力台账（第 63 轮）

> 用途：以能力级口径独立核验 `desktop-gpui` 相对 Tauri 参考壳的 46 个工具覆盖与降级边界，
> 由 `scripts/check-gpui-capability-ledger.mjs` 校验 ID 唯一、状态合法、证据 `file:line` 存在且行号落界、
> 46 个工具全覆盖、降级/砍掉占比 ≤30%。
>
> 与 1267 行组件级台账（`01-ui-parity-inventory.md`）互补：本表按用户可感知能力归类，
> 不把架构映射（前后端分流等）计为能力缺失。

## 汇总

- 工具数：**46/46**
- 能力行数：**109**（每工具 2 行基础能力 + 4 行深能力 + 8 行跨工具边界 + 表格编辑能力 1 行 + Base64 PDF 预览 1 行 + 文本编辑器重命名/参数提示 1 行）
- 已实现：**105**；降级：**4**；砍掉：**0**
- 降级+砍掉占比：**3.7%**（≤30% 门槛）
- 第 63 轮补齐：Markdown 预览保留 HTML 块为可内联编辑源码卡片（`html_block_spans` / `replace_html_block`，回车回写源码并保留后续块），CAP-01 转已实现。

## 台账

| ID | 工具 | 能力 | 状态 | 证据 | 说明 |
| --- | --- | --- | --- | --- | --- |
| TOOL-base64_codec-001 | base64_codec | Base64/Base32/Hex/URL-safe 文本与文件编解码、图片/Data URL 预览 | 已实现 | apps/desktop-gpui/src/ui/tools/base64_codec.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-base64_codec-002 | base64_codec | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-certificate_decoder-001 | certificate_decoder | PEM/DER/HEX 证书解析、ASN.1 树与元数据 | 已实现 | apps/desktop-gpui/src/ui/tools/certificate_decoder.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-certificate_decoder-002 | certificate_decoder | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-public_key_decoder-001 | public_key_decoder | SPKI / PKCS#8 / 证书公钥解析 | 已实现 | apps/desktop-gpui/src/ui/tools/public_key_decoder.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-public_key_decoder-002 | public_key_decoder | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-gzip_codec-001 | gzip_codec | 文本/文件 gzip 压缩与解压 | 已实现 | apps/desktop-gpui/src/ui/tools/gzip_codec.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-gzip_codec-002 | gzip_codec | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-html_codec-001 | html_codec | HTML 实体/标签编解码 | 已实现 | apps/desktop-gpui/src/ui/tools/html_codec.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-html_codec-002 | html_codec | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-jwt_parser-001 | jwt_parser | JWT 解码与 iat/nbf/exp 校验 | 已实现 | apps/desktop-gpui/src/ui/tools/jwt_parser.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-jwt_parser-002 | jwt_parser | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-basic_auth_generator-001 | basic_auth_generator | Basic Auth 头生成与解析 | 已实现 | apps/desktop-gpui/src/ui/tools/basic_auth.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-basic_auth_generator-002 | basic_auth_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-regex_tester-001 | regex_tester | 正则匹配/捕获/解释/替换/单测/调试器 | 已实现 | apps/desktop-gpui/src/ui/tools/regex_tester.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-regex_tester-002 | regex_tester | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-xml_xsd_tester-001 | xml_xsd_tester | XSD 1.0/1.1 校验与 XML 解析错误 | 已实现 | apps/desktop-gpui/src/ui/tools/xsd_tester.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-xml_xsd_tester-002 | xml_xsd_tester | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-json_formatter-001 | json_formatter | JSON 格式化/压缩/树/历史/多文档/JSONPath/JMESPath | 已实现 | apps/desktop-gpui/src/ui/tools/json_formatter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-json_formatter-002 | json_formatter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-json_minifier-001 | json_minifier | 文本处理工具集（行操作/统计/转义等） | 已实现 | apps/desktop-gpui/src/ui/tools/json_minifier.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-json_minifier-002 | json_minifier | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-sql_formatter-001 | sql_formatter | SQL 方言格式化（12 方言词法） | 已实现 | apps/desktop-gpui/src/ui/tools/sql_formatter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-sql_formatter-002 | sql_formatter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-xml_formatter-001 | xml_formatter | XML 格式化/转义 | 已实现 | apps/desktop-gpui/src/ui/tools/xml_formatter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-xml_formatter-002 | xml_formatter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-yaml_formatter-001 | yaml_formatter | YAML 格式化与校验 | 已实现 | apps/desktop-gpui/src/ui/tools/yaml_formatter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-yaml_formatter-002 | yaml_formatter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-toml_formatter-001 | toml_formatter | TOML 格式化与校验 | 已实现 | apps/desktop-gpui/src/ui/tools/toml_formatter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-toml_formatter-002 | toml_formatter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-hash_calculator-001 | hash_calculator | MD5/SHA/BLAKE3 文本与文件流式哈希 | 已实现 | apps/desktop-gpui/src/ui/tools/hash_calculator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-hash_calculator-002 | hash_calculator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-lorem_ipsum-001 | lorem_ipsum | Lorem 文本生成 | 已实现 | apps/desktop-gpui/src/ui/tools/lorem_ipsum.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-lorem_ipsum-002 | lorem_ipsum | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-password_generator-001 | password_generator | 密码生成（字符集/易混淆开关） | 已实现 | apps/desktop-gpui/src/ui/tools/password_generator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-password_generator-002 | password_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-qrcode_tool-001 | qrcode_tool | 二维码生成与读取 | 已实现 | apps/desktop-gpui/src/ui/tools/qrcode_tool.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-qrcode_tool-002 | qrcode_tool | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-uuid_generator-001 | uuid_generator | UUID v4/v7 生成 | 已实现 | apps/desktop-gpui/src/ui/tools/uuid_generator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-uuid_generator-002 | uuid_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-ulid_generator-001 | ulid_generator | ULID 生成 | 已实现 | apps/desktop-gpui/src/ui/tools/ulid_generator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-ulid_generator-002 | ulid_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-nanoid_generator-001 | nanoid_generator | NanoID 自定义字母表 | 已实现 | apps/desktop-gpui/src/ui/tools/nanoid_generator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-nanoid_generator-002 | nanoid_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-hmac_generator-001 | hmac_generator | HMAC-SHA 系列计算 | 已实现 | apps/desktop-gpui/src/ui/tools/hmac_generator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-hmac_generator-002 | hmac_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-otp_generator-001 | otp_generator | TOTP/HOTP 生成与校验 | 已实现 | apps/desktop-gpui/src/ui/tools/otp_generator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-otp_generator-002 | otp_generator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-aes_crypto-001 | aes_crypto | AES-GCM 加密解密 | 已实现 | apps/desktop-gpui/src/ui/tools/aes_crypto.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-aes_crypto-002 | aes_crypto | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-color_blindness_simulator-001 | color_blindness_simulator | 色盲模拟矩阵 | 已实现 | apps/desktop-gpui/src/ui/tools/color_blindness_simulator.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-color_blindness_simulator-002 | color_blindness_simulator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-image_converter-001 | image_converter | 图片格式转换/缩放/背景扁平化 | 已实现 | apps/desktop-gpui/src/ui/tools/image_converter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-image_converter-002 | image_converter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-png_compressor-001 | png_compressor | PNG 有损/无损压缩 | 已实现 | apps/desktop-gpui/src/ui/tools/png_compressor.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-png_compressor-002 | png_compressor | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-image_metadata-001 | image_metadata | 图片元数据与源图预览 | 已实现 | apps/desktop-gpui/src/ui/tools/image_metadata.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-image_metadata-002 | image_metadata | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-video_to_gif-001 | video_to_gif | 视频转 GIF（Windows Media Foundation） | 已实现 | apps/desktop-gpui/src/ui/tools/video_to_gif.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-video_to_gif-002 | video_to_gif | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-text_compare-001 | text_compare | 并排/行内比较/差异块应用/多文档 | 已实现 | apps/desktop-gpui/src/ui/tools/text_compare.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-text_compare-002 | text_compare | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-markdown_editor-001 | markdown_editor | Markdown 源码/分屏/预览、front matter/alerts/任务切换、公式/Mermaid/本地图片 | 已实现 | apps/desktop-gpui/src/ui/tools/markdown_editor.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-markdown_editor-002 | markdown_editor | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-list_comparer-001 | list_comparer | 列表比较与差异结果 | 已实现 | apps/desktop-gpui/src/ui/tools/list_comparer.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-list_comparer-002 | list_comparer | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-duplicate_detector-001 | duplicate_detector | 重复检测（行/子串/保留策略/TSV） | 已实现 | apps/desktop-gpui/src/ui/tools/duplicate_detector.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-duplicate_detector-002 | duplicate_detector | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-folder_analyzer-001 | folder_analyzer | 文件夹扫描/搜索/单文件结构化报告 | 已实现 | apps/desktop-gpui/src/ui/tools/folder_analyzer.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-folder_analyzer-002 | folder_analyzer | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-text_editor-001 | text_editor | 多标签编辑器/语法高亮/多光标/折叠/查找替换/补全/hover/语言服务/大文件只读 | 已实现 | apps/desktop-gpui/src/ui/tools/text_editor/mod.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-text_editor-002 | text_editor | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-pdf_editor-001 | pdf_editor | PDF 多文档/表单/标注/提取/合并/连续页虚拟化 | 已实现 | apps/desktop-gpui/src/ui/tools/pdf_editor.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-pdf_editor-002 | pdf_editor | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-office_editor-001 | office_editor | Word 版式还原+段落编辑、Excel 编辑导出、PPT 文本 | 已实现 | apps/desktop-gpui/src/ui/tools/office_editor.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-office_editor-002 | office_editor | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-cron_parser-001 | cron_parser | Cron 解析与自然语言描述 | 已实现 | apps/desktop-gpui/src/ui/tools/cron_parser.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-cron_parser-002 | cron_parser | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-ipv4_subnet_calculator-001 | ipv4_subnet_calculator | IPv4 子网划分与掩码 | 已实现 | apps/desktop-gpui/src/ui/tools/ipv4_subnet.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-ipv4_subnet_calculator-002 | ipv4_subnet_calculator | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-json_csv_converter-001 | json_csv_converter | JSON ↔ CSV 转换 | 已实现 | apps/desktop-gpui/src/ui/tools/json_csv_converter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-json_csv_converter-002 | json_csv_converter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-ip_parser-001 | ip_parser | IP/CIDR 解析与归属地查询 | 已实现 | apps/desktop-gpui/src/ui/tools/ip_parser.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-ip_parser-002 | ip_parser | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-timestamp_converter-001 | timestamp_converter | 时间戳/日期串/ISO 8601 转换 | 已实现 | apps/desktop-gpui/src/ui/tools/timestamp_converter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-timestamp_converter-002 | timestamp_converter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-number_base_converter-001 | number_base_converter | 2–36 进制与位宽转换 | 已实现 | apps/desktop-gpui/src/ui/tools/number_base_converter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-number_base_converter-002 | number_base_converter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-json_array_table-001 | json_array_table | JSON 数组表格/排序/CSV/TSV | 已实现 | apps/desktop-gpui/src/ui/tools/json_array_table.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-json_array_table-002 | json_array_table | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-color_converter-001 | color_converter | 颜色格式互转与解析 | 已实现 | apps/desktop-gpui/src/ui/tools/color_converter.rs:1 | GPUI 原生视图 + 共享 qraft-core/本地纯逻辑，输入校验与错误结构对齐 |
| TOOL-color_converter-002 | color_converter | 配置栏、输出、复制/发送到与键盘可达交互 | 已实现 | apps/desktop-gpui/src/ui/tools/config.rs:1 | 统一 ConfigRow/ConfigSection、输出面板与快捷键动作 |
| TOOL-office_editor-003 | office_editor | Word 标题/对齐/缩进/间距/字符样式/表格跨列底纹/嵌入图片版式还原 | 已实现 | apps/desktop-gpui/src/ui/tools/office_editor.rs:1909 | 基于 logic/office_layout.rs 解析并渲染；工作表列宽/跨列合并同源 |
| TOOL-text_editor-003 | text_editor | 内建语言服务（符号索引/F12 定义/语义补全/诊断） | 已实现 | apps/desktop-gpui/src/logic/lang_service.rs:366 | 不启动外部 LSP，纯函数实现并接入补全/hover/状态栏 |
| TOOL-markdown_editor-003 | markdown_editor | front matter/白名单内联 HTML/GitHub alerts/任务清单回写 | 已实现 | apps/desktop-gpui/src/logic/markdown_ext.rs:111 | 预览预处理与源码任务框双向同步 |
| TOOL-office_editor-004 | office_editor | 工作表列宽与跨行/跨列合并单元格 | 已实现 | apps/desktop-gpui/src/ui/tools/office_editor.rs:1683 | sheet_table 按 col_widths 与 mergeCells 整块绘制（含跨行高度） |
| TOOL-markdown_editor-004 | markdown_editor | 预览表格单元格网格化编辑并回写源码 | 已实现 | apps/desktop-gpui/src/ui/tools/markdown_editor.rs:3606 | 点击预览表格单元进入内联输入，回车回写保留对齐与围栏 |
| CAP-01 | markdown_editor | HTML 块在所见即所得编辑态内直接编辑 | 已实现 | apps/desktop-gpui/src/ui/tools/markdown_editor.rs:3423 | 预览保留 HTML 块为可内联编辑源码卡片（`html_block_spans`/`replace_html_block`），回车回写源码并保留围栏与后续块；预览不执行 HTML |
| CAP-02 | text_editor | 外部 LSP 协议接入 | 降级 | apps/desktop-gpui/src/logic/lang_service.rs:1 | 以内建语言服务替代（符号/F12/语义补全/诊断），不启动外部进程 |
| CAP-03 | office_editor | 幻灯片文本大纲与嵌入图片（对齐 Tauri 参考壳；不含动画） | 已实现 | apps/desktop-gpui/src/logic/office.rs:232 | 解析 slide rels + ppt/media 并按页渲染图片；动画与绝对定位参考壳亦未实现 |
| CAP-04 | pdf_editor | 加密 PDF 读取 | 降级 | apps/desktop-gpui/src/logic/pdf.rs:55 | 加密 PDF 返回可读错误，不绕过密码保护 |
| CAP-05 | base64_codec | 图片与 PDF 解码内嵌预览 | 已实现 | apps/desktop-gpui/src/ui/tools/base64_codec.rs:327 | 图片经 `image` 解码、PDF 首页经 hayro 栅格化为 `RenderImage` 预览（≤64MB 输入），失败回退下载卡片 |
| CAP-09 | base64_codec | 音视频解码内嵌播放 | 降级 | apps/desktop-gpui/src/ui/tools/base64_codec.rs:1295 | 音视频仅显示 MIME/体积卡片与另存，不内嵌媒体播放器 |
| CAP-06 | video_to_gif | 非 Windows 平台视频转 GIF | 降级 | apps/desktop-gpui/src/ui/tools/video_to_gif.rs:644 | 依赖 Windows Media Foundation，非 Windows 返回明确错误 |
| CAP-07 | office_editor | 工作表跨行合并单元格整块绘制 | 已实现 | apps/desktop-gpui/src/ui/tools/office_editor.rs:1683 | 跨行合并按 row_span×24 整块绘制并跳过覆盖格；跨列展宽保留 |
| CAP-08 | markdown_editor | 富文本表格网格化编辑 | 已实现 | apps/desktop-gpui/src/ui/tools/markdown_editor.rs:3606 | 点击预览单元格弹出内联输入，回车经 markdown_ext::replace_table_cell 回写源码 |
| TOOL-text_editor-004 | text_editor | 内置查找/替换浮层（历史/IME/选区内/保留大小写/正则捕获）与选区同词高亮、自动闭合 | 已实现 | apps/desktop-gpui/crates/qraft-editor-gpui/src/find.rs:278 | 组件内置可编辑查找替换浮层与替换模式解析；选区同词高亮缓存；自动闭合/包围/成对删除；宿主注入本地化文案 |
| TOOL-text_editor-005 | text_editor | 可复用 EditorTab 标签组件（文本/Markdown/JSON/PDF/Office 共用） | 已实现 | apps/desktop-gpui/crates/qraft-editor-gpui/src/tabs.rs:1 | 统一激活/脏点/固定/关闭/中键/右键/拖拽语义与 rscode 连接式视觉，保留各工具 testid 与关闭确认 |
| TOOL-text_editor-006 | text_editor | 重命名符号（F2）与参数提示（Signature Help） | 已实现 | apps/desktop-gpui/src/logic/lang_service.rs:1 | F2 打开预填原名的重命名浮层，按标识符边界跳过字符串/注释后以单次撤销原子替换；输入调用参数时按顶层逗号高亮当前参数并解析文档声明与内建签名表 |
