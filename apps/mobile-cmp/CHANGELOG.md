# Changelog — Qraft Mobile

遵循 Keep a Changelog，版本号与 `version.properties` 同步。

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
