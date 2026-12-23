# NSH 壳全量能力台账

> 用途：独立核验 `desktop-nsh` 相对 Tauri 参考壳的 46 个工具能力覆盖与降级边界，
> 由 `scripts/check-nsh-ledger.mjs` 校验 ID 唯一、状态合法、证据 `file:line` 存在且行号落界、
> 46 个工具全覆盖、降级/砍掉占比 ≤30%。

## 汇总

- 工具数：**46/46**
- 能力行数：**101**（每工具 2 行 + 跨工具边界 9 行）
- 已实现：**94**；降级：**7**；砍掉：**0**
- 降级+砍掉占比：**6.9%**（≤30% 门槛）
- 第 63 轮补齐：Markdown 所见即所得把顶层 HTML 块（块级标签/注释/raw text）编码为 `qraft-html` 可编辑代码块并在写回时解码还原，CAP-01 转已实现。
- 第 61 轮补齐：Office Word 版式还原（标题/对齐/缩进/间距/字符样式/表格跨列底纹/嵌入图片）、xlsx 列宽/跨列跨行合并；编辑器内建语言服务（符号/F12/语义补全/诊断/hover）、粘性作用域、Minimap 与括号着色。

## 台账

| ID | 工具 | 能力 | 状态 | 证据 | 说明 |
| --- | --- | --- | --- | --- | --- |
| TOOL-base64_codec-001 | base64_codec | Base64/Hex/ASCII/Basic Auth/文件/图片/Data URL 编解码 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-base64_codec-002 | base64_codec | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-certificate_decoder-001 | certificate_decoder | PEM/DER/HEX 证书解析与元数据 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-certificate_decoder-002 | certificate_decoder | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-public_key_decoder-001 | public_key_decoder | SPKI 与 PKCS#8/PKCS#1/SEC1 公钥元数据 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-public_key_decoder-002 | public_key_decoder | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-gzip_codec-001 | gzip_codec | 文本/文件 gzip 压缩与解压 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-gzip_codec-002 | gzip_codec | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-html_codec-001 | html_codec | HTML 实体/标签编解码 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-html_codec-002 | html_codec | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-jwt_parser-001 | jwt_parser | JWT 解码与 iat/nbf/exp 校验 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-jwt_parser-002 | jwt_parser | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-basic_auth_generator-001 | basic_auth_generator | Basic Auth 头生成与解析 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-basic_auth_generator-002 | basic_auth_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-regex_tester-001 | regex_tester | 正则匹配/捕获/解释/单测/模板库与调试 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-regex_tester-002 | regex_tester | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-xml_xsd_tester-001 | xml_xsd_tester | XML 格式化校验与 XSD 验证 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-xml_xsd_tester-002 | xml_xsd_tester | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-json_formatter-001 | json_formatter | JSON 格式化/压缩/树/历史/多文档/精度告警 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-json_formatter-002 | json_formatter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-json_minifier-001 | json_minifier | 文本处理工具集（转义/行操作/统计等） | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-json_minifier-002 | json_minifier | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-sql_formatter-001 | sql_formatter | SQL 方言格式化 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-sql_formatter-002 | sql_formatter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-xml_formatter-001 | xml_formatter | XML 格式与转义 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-xml_formatter-002 | xml_formatter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-yaml_formatter-001 | yaml_formatter | YAML 格式与校验 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-yaml_formatter-002 | yaml_formatter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-toml_formatter-001 | toml_formatter | TOML 格式与校验 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-toml_formatter-002 | toml_formatter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-hash_calculator-001 | hash_calculator | MD5/SHA 文本与文件哈希 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-hash_calculator-002 | hash_calculator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-lorem_ipsum-001 | lorem_ipsum | Lorem 文本生成 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-lorem_ipsum-002 | lorem_ipsum | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-password_generator-001 | password_generator | 密码生成（字符集/易混淆开关） | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-password_generator-002 | password_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-qrcode_tool-001 | qrcode_tool | 二维码生成与读取 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-qrcode_tool-002 | qrcode_tool | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-uuid_generator-001 | uuid_generator | UUID v4/v7 生成 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-uuid_generator-002 | uuid_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-ulid_generator-001 | ulid_generator | ULID 生成 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-ulid_generator-002 | ulid_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-nanoid_generator-001 | nanoid_generator | NanoID 自定义字母表 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-nanoid_generator-002 | nanoid_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-hmac_generator-001 | hmac_generator | HMAC SHA 系列计算 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-hmac_generator-002 | hmac_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-otp_generator-001 | otp_generator | TOTP/HOTP 生成与校验 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-otp_generator-002 | otp_generator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-aes_crypto-001 | aes_crypto | AES-GCM 加密解密 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-aes_crypto-002 | aes_crypto | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-color_blindness_simulator-001 | color_blindness_simulator | 色盲模拟矩阵 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-color_blindness_simulator-002 | color_blindness_simulator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-image_converter-001 | image_converter | 图片格式转换/缩放/背景扁平化 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-image_converter-002 | image_converter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-png_compressor-001 | png_compressor | PNG 有损/无损压缩 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-png_compressor-002 | png_compressor | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-image_metadata-001 | image_metadata | 图片元数据与源图预览 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-image_metadata-002 | image_metadata | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-video_to_gif-001 | video_to_gif | 视频转 GIF（Windows Media Foundation） | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-video_to_gif-002 | video_to_gif | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-text_compare-001 | text_compare | 并排/行内比较/多文档/补丁导出/同步滚动 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-text_compare-002 | text_compare | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-markdown_editor-001 | markdown_editor | Markdown 源码/分屏/预览/所见即所得/查找替换 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-markdown_editor-002 | markdown_editor | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-list_comparer-001 | list_comparer | 列表比较与差异结果 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-list_comparer-002 | list_comparer | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-duplicate_detector-001 | duplicate_detector | 重复检测（行/子串/保留策略/TSV） | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-duplicate_detector-002 | duplicate_detector | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-folder_analyzer-001 | folder_analyzer | 文件夹扫描/搜索/单文件结构化报告 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-folder_analyzer-002 | folder_analyzer | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-text_editor-001 | text_editor | 多标签编辑器/语法高亮/语言服务/大文件只读/版式辅助 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-text_editor-002 | text_editor | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-pdf_editor-001 | pdf_editor | PDF 多文档/表单/标注/提取/合并/懒渲染/导出 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-pdf_editor-002 | pdf_editor | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-office_editor-001 | office_editor | Word/Excel/PPT 阅读、版式还原、编辑与导出 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-office_editor-002 | office_editor | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-cron_parser-001 | cron_parser | Cron 解析与自然语言描述 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-cron_parser-002 | cron_parser | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-ipv4_subnet_calculator-001 | ipv4_subnet_calculator | IPv4 子网划分与掩码 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-ipv4_subnet_calculator-002 | ipv4_subnet_calculator | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-json_csv_converter-001 | json_csv_converter | JSON ↔ CSV 转换 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-json_csv_converter-002 | json_csv_converter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-ip_parser-001 | ip_parser | IP/CIDR 与归属地查询 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-ip_parser-002 | ip_parser | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-timestamp_converter-001 | timestamp_converter | 时间戳/日期串/ISO 8601 转换 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-timestamp_converter-002 | timestamp_converter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-number_base_converter-001 | number_base_converter | 2–36 进制与位宽转换 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-number_base_converter-002 | number_base_converter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-json_array_table-001 | json_array_table | JSON 数组表格/排序/CSV/TSV | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-json_array_table-002 | json_array_table | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| TOOL-color_converter-001 | color_converter | 颜色格式互转与解析 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/tools/handlers.rs:1 | qraft-core 共享执行器 / 共享纯逻辑，错误结构与 Tauri 一致 |
| TOOL-color_converter-002 | color_converter | 专用 TSX 视图/工作区、配置栏、输出与复制/导出交互 | 已实现 | apps/desktop-nsh/src/tool-view.tsx:84 | ToolView 按 workspaceKind 与 toolId 分派到专用视图/工作区；nsh test 全量覆盖 |
| CAP-01 | markdown_editor | HTML 块在所见即所得视图中编辑 | 已实现 | apps/desktop-nsh/src/workspaces/markdown.tsx:960 | `encodeHtmlBlocks` 把顶层 HTML 块编码为 `qraft-html` 代码块供 RichEditor 直接编辑，`decodeHtmlBlocks` 写回时还原原始 HTML 块并跳过普通围栏代码 |
| CAP-02 | text_editor | 外部 LSP 协议接入 | 降级 | apps/desktop-nsh/ext/qraft-native/src/logic.rs:28 | 以内建语言服务替代（符号/F12 定义/语义补全/诊断/hover），不启动外部进程 |
| CAP-03 | office_editor | 幻灯片嵌入图片解析与渲染 | 已实现 | apps/desktop-nsh/ext/qraft-native/src/workspaces.rs:1098 | 复用共享 `office` 解析 slide rels + ppt/media，DTO 携带 data URI，Office 工作区按页渲染图片（240×135 contain） |
| CAP-09 | office_editor | 幻灯片动画版式 | 降级 | apps/desktop-nsh/src/workspaces/office.tsx:1068 | 图片已解析渲染；动画/绝对定位与 Tauri 参考壳同样未实现 |
| CAP-04 | pdf_editor | 加密 PDF 读取 | 降级 | apps/desktop-nsh/ext/qraft-native/src/workspaces.rs:554 | 加密 PDF 返回可读错误，不绕过密码保护 |
| CAP-05 | base64_codec | 音视频/PDF 解码内嵌预览播放 | 降级 | apps/desktop-nsh/README.md:117 | 仅提供文件信息与另存，不做内嵌媒体播放器 |
| CAP-06 | video_to_gif | 非 Windows 平台视频转 GIF | 降级 | apps/desktop-nsh/ext/qraft-native/src/logic.rs:71 | 依赖 Windows Media Foundation，非 Windows 返回明确错误 |
| CAP-07 | markdown_editor | 粘贴图片落盘资源与打印导出 | 降级 | apps/desktop-nsh/README.md:117 | NSH 无系统打印通道；图片以链接/外链渲染，不自动落盘资源 |
| CAP-08 | office_editor | doc/xls/ppt 旧二进制格式版式还原 | 降级 | apps/desktop-nsh/ext/qraft-native/src/workspaces.rs:927 | 旧格式展示转换指引与文本信息，版式还原仅覆盖 OOXML（docx/xlsx） |
