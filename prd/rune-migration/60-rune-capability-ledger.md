# Rune 壳全量能力台账

> 用途：独立核验 `desktop-rune` 相对 Tauri 参考壳的 46 个工具能力覆盖与降级边界，
> 由 `scripts/check-rune-ledger.mjs` 校验 ID 唯一、状态合法、证据 `file:line` 存在且行号落界、
> 46 个工具全覆盖、降级/砍掉占比 ≤30%。

## 汇总

- 工具数：**46/46**
- 能力行数：**101**（每工具 2 行 + 跨工具边界 9 行）
- 已实现：**95**；降级：**6**；砍掉：**0**
- 降级+砍掉占比：**5.9%**（≤30% 门槛）
- 第 63 轮补齐：Markdown 富文本视图以可编辑 `qraft-html` 代码块承载 HTML 块并原样写回；幻灯片解析并渲染嵌入图片（role=image/alt）；工作表行跨合并按 `row_span×24` 整块绘制。CAP-01/CAP-03/CAP-07 转已实现。

## 台账

| ID | 工具 | 能力 | 状态 | 证据 | 说明 |
| --- | --- | --- | --- | --- | --- |
| TOOL-base64_codec-001 | base64_codec | 编解码 10/9 模式、文件/图片/Data URL 与错误结构 | 已实现 | apps/desktop-rune/src/tools/run.rs:156 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-base64_codec-002 | base64_codec | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-certificate_decoder-001 | certificate_decoder | PEM/DER/HEX 证书解析与元数据 | 已实现 | apps/desktop-rune/src/tools/run.rs:193 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-certificate_decoder-002 | certificate_decoder | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-public_key_decoder-001 | public_key_decoder | SPKI 与 PKCS#8/PKCS#1/SEC1 公钥元数据 | 已实现 | apps/desktop-rune/src/tools/run.rs:194 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-public_key_decoder-002 | public_key_decoder | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-gzip_codec-001 | gzip_codec | 文本/文件 gzip 压缩与解压 | 已实现 | apps/desktop-rune/src/tools/run.rs:157 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-gzip_codec-002 | gzip_codec | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-html_codec-001 | html_codec | HTML 实体/标签编解码 | 已实现 | apps/desktop-rune/src/tools/run.rs:158 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-html_codec-002 | html_codec | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-jwt_parser-001 | jwt_parser | JWT 解码与 iat/nbf/exp 校验 | 已实现 | apps/desktop-rune/src/tools/run.rs:159 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-jwt_parser-002 | jwt_parser | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-basic_auth_generator-001 | basic_auth_generator | Basic Auth 头生成与解析 | 已实现 | apps/desktop-rune/src/tools/run.rs:160 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-basic_auth_generator-002 | basic_auth_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-regex_tester-001 | regex_tester | 正则匹配/捕获/解释/单测/调试器 | 已实现 | apps/desktop-rune/src/tools/run.rs:161 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-regex_tester-002 | regex_tester | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-xml_xsd_tester-001 | xml_xsd_tester | XML 格式化校验与 XSD 验证 | 已实现 | apps/desktop-rune/src/tools/run.rs:196 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-xml_xsd_tester-002 | xml_xsd_tester | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-json_formatter-001 | json_formatter | JSON 格式化/压缩/树/历史/多文档 | 已实现 | apps/desktop-rune/src/tools/run.rs:162 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-json_formatter-002 | json_formatter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-json_minifier-001 | json_minifier | 文本处理工具集（转义/行操作/统计等） | 已实现 | apps/desktop-rune/src/tools/run.rs:164 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-json_minifier-002 | json_minifier | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-sql_formatter-001 | sql_formatter | SQL 方言格式化 | 已实现 | apps/desktop-rune/src/tools/run.rs:165 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-sql_formatter-002 | sql_formatter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-xml_formatter-001 | xml_formatter | XML 格式与转义 | 已实现 | apps/desktop-rune/src/tools/run.rs:166 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-xml_formatter-002 | xml_formatter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-yaml_formatter-001 | yaml_formatter | YAML 格式与校验 | 已实现 | apps/desktop-rune/src/tools/run.rs:167 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-yaml_formatter-002 | yaml_formatter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-toml_formatter-001 | toml_formatter | TOML 格式与校验 | 已实现 | apps/desktop-rune/src/tools/run.rs:168 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-toml_formatter-002 | toml_formatter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-hash_calculator-001 | hash_calculator | MD5/SHA/BLAKE3 文本与文件流式哈希 | 已实现 | apps/desktop-rune/src/tools/run.rs:169 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-hash_calculator-002 | hash_calculator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-lorem_ipsum-001 | lorem_ipsum | Lorem 文本生成 | 已实现 | apps/desktop-rune/src/tools/run.rs:170 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-lorem_ipsum-002 | lorem_ipsum | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-password_generator-001 | password_generator | 密码生成（字符集/易混淆开关） | 已实现 | apps/desktop-rune/src/tools/run.rs:171 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-password_generator-002 | password_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-qrcode_tool-001 | qrcode_tool | 二维码生成与读取 | 已实现 | apps/desktop-rune/src/tools/run.rs:172 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-qrcode_tool-002 | qrcode_tool | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-uuid_generator-001 | uuid_generator | UUID v4/v7 生成 | 已实现 | apps/desktop-rune/src/tools/run.rs:173 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-uuid_generator-002 | uuid_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-ulid_generator-001 | ulid_generator | ULID 生成 | 已实现 | apps/desktop-rune/src/tools/run.rs:174 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-ulid_generator-002 | ulid_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-nanoid_generator-001 | nanoid_generator | NanoID 自定义字母表 | 已实现 | apps/desktop-rune/src/tools/run.rs:175 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-nanoid_generator-002 | nanoid_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-hmac_generator-001 | hmac_generator | HMAC SHA 系列计算 | 已实现 | apps/desktop-rune/src/tools/run.rs:176 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-hmac_generator-002 | hmac_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-otp_generator-001 | otp_generator | TOTP/HOTP 生成与校验 | 已实现 | apps/desktop-rune/src/tools/run.rs:177 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-otp_generator-002 | otp_generator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-aes_crypto-001 | aes_crypto | AES-GCM 加密解密 | 已实现 | apps/desktop-rune/src/tools/run.rs:178 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-aes_crypto-002 | aes_crypto | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-color_blindness_simulator-001 | color_blindness_simulator | 色盲模拟矩阵 | 已实现 | apps/desktop-rune/src/tools/run.rs:195 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-color_blindness_simulator-002 | color_blindness_simulator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-image_converter-001 | image_converter | 图片格式转换/缩放/背景扁平化 | 已实现 | apps/desktop-rune/src/tools/run.rs:190 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-image_converter-002 | image_converter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-png_compressor-001 | png_compressor | PNG 有损/无损压缩 | 已实现 | apps/desktop-rune/src/tools/run.rs:191 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-png_compressor-002 | png_compressor | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-image_metadata-001 | image_metadata | 图片元数据与源图预览 | 已实现 | apps/desktop-rune/src/tools/run.rs:189 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-image_metadata-002 | image_metadata | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-video_to_gif-001 | video_to_gif | 视频转 GIF（Windows Media Foundation） | 已实现 | apps/desktop-rune/src/tools/run.rs:198 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-video_to_gif-002 | video_to_gif | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-text_compare-001 | text_compare | 并排/行内比较/多文档/补丁导出 | 已实现 | apps/desktop-rune/src/tools/run.rs:188 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-text_compare-002 | text_compare | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-markdown_editor-001 | markdown_editor | Markdown 源码/分屏/预览/富文本编辑 | 已实现 | apps/desktop-rune/src/tools/documents.rs:1052 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-markdown_editor-002 | markdown_editor | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-list_comparer-001 | list_comparer | 列表比较与差异结果 | 已实现 | apps/desktop-rune/src/tools/run.rs:186 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-list_comparer-002 | list_comparer | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-duplicate_detector-001 | duplicate_detector | 重复检测（行/子串/保留策略/TSV） | 已实现 | apps/desktop-rune/src/tools/run.rs:187 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-duplicate_detector-002 | duplicate_detector | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-folder_analyzer-001 | folder_analyzer | 文件夹扫描/搜索/单文件结构化报告 | 已实现 | apps/desktop-rune/src/tools/run.rs:134 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-folder_analyzer-002 | folder_analyzer | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-text_editor-001 | text_editor | 多标签编辑器/语法高亮/语言服务/大文件只读 | 已实现 | apps/desktop-rune/src/tools/run.rs:199 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-text_editor-002 | text_editor | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-pdf_editor-001 | pdf_editor | PDF 多文档/表单/标注/提取/合并/搜索 | 已实现 | apps/desktop-rune/src/tools/documents.rs:706 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-pdf_editor-002 | pdf_editor | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-office_editor-001 | office_editor | Word/Excel/PPT 阅读、版式、编辑与导出 | 已实现 | apps/desktop-rune/src/tools/documents.rs:960 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-office_editor-002 | office_editor | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-cron_parser-001 | cron_parser | Cron 解析与自然语言描述 | 已实现 | apps/desktop-rune/src/tools/run.rs:179 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-cron_parser-002 | cron_parser | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-ipv4_subnet_calculator-001 | ipv4_subnet_calculator | IPv4 子网划分与掩码 | 已实现 | apps/desktop-rune/src/tools/run.rs:180 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-ipv4_subnet_calculator-002 | ipv4_subnet_calculator | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-json_csv_converter-001 | json_csv_converter | JSON ↔ CSV 转换 | 已实现 | apps/desktop-rune/src/tools/run.rs:181 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-json_csv_converter-002 | json_csv_converter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-ip_parser-001 | ip_parser | IP/CIDR 与归属地查询 | 已实现 | apps/desktop-rune/src/tools/run.rs:197 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-ip_parser-002 | ip_parser | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-timestamp_converter-001 | timestamp_converter | 时间戳/日期串/ISO 8601 转换 | 已实现 | apps/desktop-rune/src/tools/run.rs:182 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-timestamp_converter-002 | timestamp_converter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-number_base_converter-001 | number_base_converter | 2–36 进制与位宽转换 | 已实现 | apps/desktop-rune/src/tools/run.rs:183 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-number_base_converter-002 | number_base_converter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-json_array_table-001 | json_array_table | JSON 数组表格/排序/CSV/TSV | 已实现 | apps/desktop-rune/src/tools/run.rs:184 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-json_array_table-002 | json_array_table | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| TOOL-color_converter-001 | color_converter | 颜色格式互转与解析 | 已实现 | apps/desktop-rune/src/tools/run.rs:185 | qraft-core 共享执行器 / 共享纯逻辑，输入校验与错误结构一致 |
| TOOL-color_converter-002 | color_converter | 壳层配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-rune/src/app_tests.rs:8 | every_tool_opens_and_renders 覆盖 46 工具打开与渲染冒烟 |
| CAP-01 | markdown_editor | HTML 块在富文本视图中编辑 | 已实现 | apps/desktop-rune/src/logic/markdown_rich.rs:32 | HTML 块编码为可编辑 `qraft-html` 代码块，`rich_to_markdown` 还原原始 HTML 块，不再回退分屏 |
| CAP-02 | text_editor | 外部 LSP 协议接入 | 降级 | apps/desktop-rune/src/logic/lang_service.rs:1 | 以本地内建语言服务替代（符号/语义补全/F12 定义/诊断），不启动外部进程 |
| CAP-03 | office_editor | 幻灯片嵌入图片解析与渲染 | 已实现 | apps/desktop-rune/src/ui/documents.rs:2323 | 共享 `office` 解析 slide rels + ppt/media 并按页渲染图片（240×135 contain，role=image/alt）；动画与参考壳同边界 |
| CAP-04 | pdf_editor | 加密 PDF 读取 | 降级 | apps/desktop-rune/src/tools/documents.rs:2520 | 加密 PDF 返回可读错误，不绕过密码保护 |
| CAP-05 | base64_codec | 音视频/PDF 解码内嵌预览播放 | 降级 | apps/desktop-rune/README.md:162 | 仅提供文件信息与另存，不做内嵌媒体播放 |
| CAP-06 | video_to_gif | 非 Windows 平台视频转 GIF | 降级 | apps/desktop-rune/README.md:152 | 依赖 Windows Media Foundation，非 Windows 返回明确错误 |
| CAP-07 | office_editor | 工作表行跨合并单元格整块绘制 | 已实现 | apps/desktop-rune/src/ui/documents.rs:2027 | 行跨合并起始格按 `row_span×24` 整块绘制并提升绘制层，覆盖行透明背景 + 占位保持列对齐 |
| CAP-08 | text_editor | 吸顶与缩进参考线绘制 | 降级 | apps/desktop-rune/README.md:169 | rune-kit CodeEditor 暂无对应绘制钩子，已用粘性作用域条与折叠补足导航 |
| CAP-09 | markdown_editor | 富文本表格网格化渲染 | 降级 | apps/desktop-rune/src/logic/markdown_rich.rs:17 | 富文本以 ▦/▥ 行编码结构化编辑表格，网格渲染在预览/分屏完成 |
